//! `crew exec`: drive one broker child to the end of one task. The broker is this same binary
//! re-exec'd with `--broker-plugin`, over JSON lines — the wire the `/crew` pane uses.
use crate::execcli::Opts;
use crate::execevent::{Run, EXIT_FAILED};
use crew_hive::childproc::no_console_window;
use crew_plugin::{PluginCommand, PluginEvent};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

/// Run `opts`; the exit code. stdout gets the answer only.
pub(crate) fn run(opts: &Opts) -> i32 {
    let fail = |m: String| {
        eprintln!("crew exec: {m}");
        EXIT_FAILED
    };
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => return fail(format!("cannot find the crew binary: {e}")),
    };
    // stderr is inherited so the broker's own diagnostics stay on the caller's stderr.
    let mut cmd = Command::new(exe);
    no_console_window(&mut cmd);
    // The settings the pane's and the daemon's brokers get (the spend cap), so a headless run
    // honours the user's `task_budget_usd` too.
    cmd.envs(crate::config::CrewConfig::load().broker_env());
    let spawned = cmd
        .arg("--broker-plugin")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn();
    let mut child = match spawned {
        Ok(c) => c,
        Err(e) => return fail(format!("cannot start the broker: {e}")),
    };
    let mut stdin = child.stdin.take().expect("stdin was piped");
    let stdout = child.stdout.take().expect("stdout was piped");
    let (tx, rx) = mpsc::channel::<PluginEvent>();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Ok(ev) = serde_json::from_str(&line) {
                if tx.send(ev).is_err() {
                    return;
                }
            }
        }
    });
    let mut send = |c: &PluginCommand| -> std::io::Result<()> {
        writeln!(stdin, "{}", serde_json::to_string(c).unwrap_or_default())?;
        stdin.flush()
    };
    let hello = PluginCommand::Hello { v: 1 };
    let go = PluginCommand::Send {
        channel: "crew".into(),
        text: opts.prompt.clone(),
        seq: 1,
    };
    if send(&hello).and_then(|_| send(&go)).is_err() {
        return fail("the broker closed its input".into());
    }
    let mut state = Run::new(opts.allow);
    let deadline = opts.timeout.map(|t| Instant::now() + t);
    // A closed channel means the broker's output ended before the task did.
    while !state.done {
        let ev = match deadline {
            Some(d) => next(&rx, d).map_err(|e| e == RecvTimeoutError::Timeout),
            None => rx.recv().map_err(|_| false),
        };
        let ev = match ev {
            Ok(ev) => ev,
            Err(timed_out) => {
                // A kill would skip the broker's `reap_all`, so a `sys:spawn` server or a running
                // `sys:run` group (own process groups) would outlive it. `/stop` ends the task
                // and its processes, EOF lets the broker exit; `reap` kills only after its grace.
                if timed_out {
                    let stop = PluginCommand::Send {
                        channel: "crew".into(),
                        text: "/stop".into(),
                        seq: 2,
                    };
                    let _ = send(&stop);
                }
                drop(stdin);
                let grace = Instant::now() + GRACE;
                // What the stopped task leaves changed is said on its way out.
                while let (true, false, Ok(ev)) = (timed_out, state.done, next(&rx, grace)) {
                    let r = state.absorb(ev);
                    r.log.iter().for_each(|l| eprintln!("{l}"));
                }
                reap(&mut child, grace);
                return fail(match timed_out {
                    true => "timed out (--timeout)".into(),
                    false => "the broker exited before the task finished".into(),
                });
            }
        };
        let r = state.absorb(ev);
        r.log.iter().for_each(|l| eprintln!("{l}"));
        if let Some(c) = r.reply {
            let _ = send(&c);
        }
    }
    drop(stdin); // EOF: the broker finishes up and exits
    reap(&mut child, Instant::now() + GRACE);
    if let Some(a) = &state.answer {
        let _ = writeln!(std::io::stdout(), "{a}");
    }
    if state.answer.is_none() && state.errors.is_empty() && !state.refused {
        eprintln!("crew exec: the task ended with no answer");
    }
    state.exit_code()
}

/// How long a broker told to end may take before it is killed.
const GRACE: Duration = Duration::from_secs(10);

/// The next event before `until`.
fn next(rx: &mpsc::Receiver<PluginEvent>, until: Instant) -> Result<PluginEvent, RecvTimeoutError> {
    rx.recv_timeout(until.saturating_duration_since(Instant::now()))
}

/// Wait for the broker to exit; at `until` kill it, so a script never hangs on it.
fn reap(child: &mut Child, until: Instant) {
    while Instant::now() < until {
        if matches!(child.try_wait(), Ok(Some(_))) {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
}
