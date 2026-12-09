//! `crew pane run` and `crew pane wait` on the CLI side (step 5 of
//! docs/plan/pane-control.md). `wait` polls: every answer is immediate, so
//! the socket's one-request-per-connection shape holds for a two-hour wait.
//!
//! Exit codes: the command's own code (taken modulo 256); 1 when the run
//! ended without reporting one; 124 when `--for` ran out first (as
//! `timeout(1)` does); and `crew pane`'s usual 2, 3 and 4.
use std::path::Path;
use std::time::{Duration, Instant};

use crate::ipc_types::{Reply, Request, PROTOCOL_V};
use crate::ipcwire::Miss;
use crate::panecli::Line;
use crate::paneops::{PaneAct, RunSpec};

/// How often `wait` asks.
const POLL: Duration = Duration::from_millis(250);

/// The exit code for `--for` running out.
pub(crate) const TIMED_OUT: i32 = 124;

/// `run`'s spec from the line: argv, and the directory the CLI stands in
/// unless `--cwd` names another (relative to it).
pub(crate) fn spec(l: &Line) -> Result<RunSpec, String> {
    if l.words.is_empty() {
        return Err("run needs a command".into());
    }
    let here = std::env::current_dir().ok();
    let cwd = match (&l.run.cwd, here) {
        (Some(d), Some(h)) => Some(h.join(d)),
        (Some(d), None) => Some(d.into()),
        (None, h) => h,
    };
    Ok(RunSpec {
        argv: l.words.clone(),
        cwd: cwd.map(|d| d.to_string_lossy().into_owned()),
        ..l.run.clone()
    })
}

/// The pane `wait` watches (or `focus` brings forward): named outright.
/// `$CREW_PANE` is never the default, since a pane waiting on itself waits
/// forever, and the focused pane is the user's, not the script's.
pub(crate) fn wait_target(l: &Line) -> Result<String, String> {
    match (l.words.as_slice(), &l.pane) {
        ([], Some(p)) => Ok(p.clone()),
        ([p], None) => Ok(p.clone()),
        ([], None) => Err(format!("{} needs a PANE", l.verb)),
        _ => Err(format!("{} takes one PANE", l.verb)),
    }
}

/// `30s`, `5m`, `2h`, `500ms`, or bare seconds, in milliseconds.
pub(crate) fn duration_ms(s: &str) -> Result<u64, String> {
    let bad = || format!("--for takes a duration like 30s, 5m or 2h, not `{s}`");
    let (n, scale) = match s {
        _ if s.ends_with("ms") => (&s[..s.len() - 2], 1),
        _ if s.ends_with('s') => (&s[..s.len() - 1], 1000),
        _ if s.ends_with('m') => (&s[..s.len() - 1], 60_000),
        _ if s.ends_with('h') => (&s[..s.len() - 1], 3_600_000),
        _ => (s, 1000),
    };
    let n: u64 = n.parse().map_err(|_| bad())?;
    n.checked_mul(scale).ok_or_else(bad)
}

/// After the first exchange of a `wait`, or a `run --wait`: poll until the
/// run ends or `--for` runs out. The exit code.
pub(crate) fn follow(path: &Path, first: Result<Reply, Miss>, l: &Line) -> i32 {
    let deadline = l
        .for_ms
        .map(|ms| Instant::now() + Duration::from_millis(ms));
    let mut got = match first {
        // `run --wait`: the pane opened; now watch it.
        Ok(Reply::Done { pane }) if l.verb == "run" => ask(path, &pane),
        other => other,
    };
    loop {
        match got {
            Ok(Reply::Running { pane }) => {
                if deadline.is_some_and(|d| Instant::now() >= d) {
                    eprintln!("crew pane: {pane} is still running");
                    return TIMED_OUT;
                }
                std::thread::sleep(POLL);
                got = ask(path, &pane);
            }
            Ok(Reply::Ended { pane, code }) => return ended(&pane, code, l.json),
            other => {
                let (out, code) = crate::panecli::outcome(other, l);
                eprintln!("{out}");
                return code.max(1);
            }
        }
    }
}

fn ask(path: &Path, pane: &str) -> Result<Reply, Miss> {
    let req = Request::Pane {
        v: PROTOCOL_V,
        pane: Some(pane.to_string()),
        act: PaneAct::Wait,
    };
    crate::ipcwire::call(path, &req)
}

/// Say how the run ended; its exit code.
pub(crate) fn ended(pane: &str, code: Option<i32>, json: bool) -> i32 {
    if json {
        let v = serde_json::json!({ "pane": pane, "code": code });
        print!("{}", crate::panecli_out::json(&v));
    }
    match code {
        Some(c) => c.rem_euclid(256),
        None => {
            eprintln!("crew pane: {pane} ended without reporting an exit code");
            1
        }
    }
}

#[cfg(test)]
#[path = "panecli_run_tests.rs"]
mod tests;

#[cfg(all(test, unix))]
#[path = "panecli_follow_tests.rs"]
mod follow_tests;
