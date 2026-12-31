//! `sys:run` — one shell command, bounded: `/bin/sh -c`, null stdin, both
//! pipes drained on threads (capped at [`super::systools::CAP`], but always
//! drained so a chatty child never blocks on a full pipe), child killed at
//! the deadline. The broker is a subprocess, so blocking here never touches
//! the app's winit thread; the timeout bounds the hop.
//! `sys:run` is Unix-only (it relies on `/bin/sh`, process groups, and
//! `/bin/kill`); on other platforms `run` returns an error so the crate still
//! compiles and the rest of the `sys` tools (read/write/list) stay available.
#[cfg(unix)]
use std::io::Read;
#[cfg(unix)]
use std::os::unix::process::CommandExt;
#[cfg(unix)]
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;
#[cfg(unix)]
use std::sync::atomic::Ordering;
#[cfg(unix)]
use std::sync::mpsc;
#[cfg(unix)]
use std::time::{Duration, Instant};

#[cfg(unix)]
use super::{runlate::Killed, systools::CAP};

/// A command no task's stop can reach (`!cmd`): only its deadline ends it.
pub(crate) fn run(cmd: &str) -> Result<String, String> {
    run_until(cmd, &AtomicBool::new(false))
}

/// Non-Unix platforms have no `/bin/sh`; report that plainly to the agent.
#[cfg(not(unix))]
pub(crate) fn run_until(_cmd: &str, _stop: &AtomicBool) -> Result<String, String> {
    Err("sys:run is only supported on Unix platforms".into())
}

/// Per-command deadline. `CREW_SYS_TIMEOUT_MS` overrides.
///
/// Two minutes, not thirty seconds. A build or a test suite is the command an
/// agent most wants to run and the one most likely to be slow, and at 30 s
/// `cargo test` on any real project failed — so the most valuable use of the
/// shell was the one that did not work. One model call already gets 180 s
/// (`session::call_timeout`); giving the agent's slowest operation a sixth of
/// what its own thinking gets was the wrong way round.
///
/// It stays under that 180 s so a command cannot outlive the dial it belongs
/// to, and a genuinely hung command is still bounded — and interruptible, with
/// Esc, which sets the task's flag [`run_until`] watches.
#[cfg(unix)]
pub(crate) const DEFAULT_TIMEOUT_MS: u64 = 120_000;

/// The two halves of that reasoning, pinned at compile time rather than in a
/// test: long enough for a real build, and strictly inside the hop waiting on
/// it. Lower either bound and the build stops, not the suite.
#[cfg(unix)]
const _: () = assert!(
    DEFAULT_TIMEOUT_MS >= 120_000 && DEFAULT_TIMEOUT_MS < super::session::DEFAULT_CALL_TIMEOUT_MS
);

#[cfg(unix)]
fn timeout() -> Duration {
    let ms = std::env::var("CREW_SYS_TIMEOUT_MS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(DEFAULT_TIMEOUT_MS);
    Duration::from_millis(ms)
}

/// `cmd`, killed at its deadline, or as soon as its task is stopped (`stop`).
#[cfg(unix)]
pub(crate) fn run_until(cmd: &str, stop: &AtomicBool) -> Result<String, String> {
    run_with(cmd, timeout(), stop).map(super::sysfence::noted)
}

#[cfg(unix)]
pub(crate) fn run_with(cmd: &str, timeout: Duration, stop: &AtomicBool) -> Result<String, String> {
    if stop.load(Ordering::Relaxed) {
        return Err(super::runlate::NOT_STARTED.into());
    }
    let mut child = super::sysfence::shell(cmd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // Put `sh` in its own new process group (pgid == its own pid). A command
        // can background a descendant (`sleep 5 &`, `nohup … &`, disown) that
        // inherits our pipe write-ends and outlives `sh`; `try_wait()` sees only
        // `sh`, and a drain thread's `read()` ends only when every writer has
        // closed the pipe. Owning the group lets us kill the whole subtree at
        // once, by pgid.
        .process_group(0)
        .spawn()
        .map_err(|e| format!("spawn /bin/sh: {e}"))?;
    let pgid = child.id();

    // Each drain thread sends its result over a channel instead of being
    // joined directly: a join() blocks unboundedly on the thread finishing,
    // which only happens once its pipe end sees EOF. If a backgrounded
    // descendant is still holding the pipe open, that may never happen. A
    // channel lets the receiver bound the wait with `recv_timeout` instead.
    let (out_tx, out_rx) = mpsc::channel();
    let (err_tx, err_rx) = mpsc::channel();
    drain(child.stdout.take().expect("piped"), out_tx);
    drain(child.stderr.take().expect("piped"), err_tx);

    let deadline = Instant::now() + timeout;
    let status = loop {
        let why = match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if stop.load(Ordering::Relaxed) => Killed::Stopped,
            Ok(None) if Instant::now() >= deadline => Killed::Late(timeout),
            Ok(None) => {
                std::thread::sleep(Duration::from_millis(20));
                continue;
            }
            Err(e) => return Err(format!("wait: {e}")),
        };
        let _ = child.kill();
        let _ = child.wait();
        // That reaches only `sh`; sweeping the group stops what it left in the background too
        // and closes the pipes: what it had printed is where it was (`runlate`).
        kill_group(pgid);
        let grace = Duration::from_millis(500);
        let out = out_rx.recv_timeout(grace).ok();
        let printed = out.zip(err_rx.recv_timeout(grace).ok());
        return Err(super::runlate::said(why, printed));
    };

    // `sh` exiting doesn't mean the group is empty — a backgrounded
    // descendant can outlive it. Kill the group now so any such descendant
    // releases the pipe, then bound how long we wait for each drain thread's
    // result: a small grace (<=500ms), since the group kill should make the
    // pipes close almost at once; if a result still doesn't show up (e.g. an
    // unkillable descendant), proceed with what we have rather than block.
    kill_group(pgid);
    let grace = deadline
        .saturating_duration_since(Instant::now())
        .min(Duration::from_millis(500));
    let (stdout, out_cut) = out_rx.recv_timeout(grace).unwrap_or_default();
    let (stderr, err_cut) = err_rx.recv_timeout(grace).unwrap_or_default();
    // A command that ran and failed is still `Ok`: `runfit::failed` reads the exit line.
    let (code, cut) = (status.code().unwrap_or(-1), out_cut || err_cut);
    Ok(super::runfit::fit(code, &stdout, &stderr, cut))
}

/// Best-effort termination of a whole process group (`sh` and anything it
/// backgrounded). No `libc`/`nix` dependency is available here, so this
/// shells out to `/bin/kill -<signal> -<pgid>`, which is the standard way to
/// signal a group by pid on unix. `sh`'s pid is the group's pgid because the
/// group was created via `process_group(0)` at spawn time. TERM first to let
/// well-behaved processes clean up, then KILL to guarantee they're gone;
/// both are best-effort since the group may already be empty.
#[cfg(unix)]
pub(super) fn kill_group(pgid: u32) {
    signal_group("-TERM", pgid);
    std::thread::sleep(Duration::from_millis(20));
    signal_group("-KILL", pgid);
}

/// One signal to a whole group — also what `sys:kill` uses to send TERM alone
/// and give the process its grace before the KILL (`sysbg`).
#[cfg(unix)]
pub(super) fn signal_group(sig: &str, pgid: u32) {
    // An already-empty group prints "No such process"; expected, so silenced.
    let _ = Command::new("/bin/kill")
        .args([sig, "--", &format!("-{pgid}")])
        .stderr(Stdio::null())
        .status();
}

/// Drain a pipe fully on a thread, keeping at most [`CAP`] bytes, and send
/// the kept text (lossy UTF-8) plus whether anything was dropped back over
/// `tx`. Using a channel (rather than returning a `JoinHandle` to `join()`)
/// lets the caller bound how long it waits for this thread instead of
/// blocking until the pipe sees EOF, which a still-running backgrounded
/// descendant holding the write end could delay indefinitely.
#[cfg(unix)]
fn drain(mut pipe: impl Read + Send + 'static, tx: mpsc::Sender<(String, bool)>) {
    std::thread::spawn(move || {
        let mut kept = Vec::new();
        let mut buf = [0u8; 8192];
        let mut cut = false;
        while let Ok(n) = pipe.read(&mut buf) {
            if n == 0 {
                break;
            }
            if kept.len() < CAP {
                let take = n.min(CAP - kept.len());
                kept.extend_from_slice(&buf[..take]);
                cut |= take < n;
            } else {
                cut = true;
            }
        }
        let _ = tx.send((String::from_utf8_lossy(&kept).into_owned(), cut));
    });
}

#[cfg(all(test, unix))]
#[path = "sysrun_tests.rs"]
mod tests;
