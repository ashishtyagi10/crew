//! `crew status STATE [MSG]`: say what the program in this terminal is doing,
//! as an OSC 7501 report (docs/plan/pane-control.md, Part 2), so a shell
//! script or an agent's hook gets a one-liner instead of a base64 pipeline.
//!
//! It writes to the controlling terminal (`/dev/tty`; `CONOUT$` on Windows),
//! not to stdout, so it works from a hook whose output is captured, and it
//! never talks to the socket, so it works through `ssh` and in any terminal
//! that speaks the protocol. The report is built and checked by
//! [`crew_term::status_report`]: what the terminal will store is what was asked.
//!
//! Exit codes: 0 written, 1 no terminal to write to, 64 a bad command line.
//! Never 2: a Claude Code hook exiting 2 blocks the action it hooks.
use std::io::Write;
use std::path::Path;

use crew_term::{BlockKind, ProgState, Record};

pub(crate) const USAGE: &str = "\
usage: crew status STATE [MSG] [--id ID] [--app APP] [--kind KIND] [--progress N] [--title TEXT]
       crew status clear [--id ID]
  STATE     idle, working, done, blocked or error
  MSG       one line saying what, shown on the pane's card (-- before one starting with -)
  --id      a record of its own under this terminal, e.g. build/test (clear takes it and all under it)
  --kind    with blocked: permission, question or auth
  --progress  0 to 100, with working or blocked
writes OSC 7501 to this terminal; exit 0 written, 1 no terminal, 64 bad command line";

/// Exit code for a bad command line (sysexits' EX_USAGE, as `crew ask`).
const BAD_LINE: i32 = 64;

#[cfg(windows)]
const TTY: &str = "CONOUT$";
#[cfg(not(windows))]
const TTY: &str = "/dev/tty";

/// Run `crew status <args>`; the process exit code.
pub(crate) fn run(args: &[String]) -> i32 {
    emit(args, Path::new(TTY))
}

/// Parse `args` and write the report to `tty`.
pub(crate) fn emit(args: &[String], tty: &Path) -> i32 {
    if matches!(
        args.first().map(String::as_str),
        Some("-h" | "--help" | "help")
    ) {
        println!("{USAGE}");
        return 0;
    }
    let seq = match parse(args).and_then(|(id, r)| crew_term::status_report(&id, r.as_ref())) {
        Ok(seq) => seq,
        Err(why) => {
            eprintln!("crew status: {why}\n{USAGE}");
            return BAD_LINE;
        }
    };
    let wrote = std::fs::OpenOptions::new()
        .write(true)
        .open(tty)
        .and_then(|mut t| t.write_all(seq.as_bytes()).and_then(|_| t.flush()));
    match wrote {
        Ok(()) => 0,
        Err(e) => {
            eprintln!(
                "crew status: no terminal to write to ({}: {e})",
                tty.display()
            );
            1
        }
    }
}

/// `(id, record)`, the record `None` for `clear`; or what is wrong.
pub(crate) fn parse(args: &[String]) -> Result<(String, Option<Record>), String> {
    let mut words: Vec<&str> = Vec::new();
    let (mut id, mut app, mut kind, mut progress, mut title) = (None, None, None, None, None);
    let mut it = args.iter();
    let mut flags = true;
    while let Some(a) = it.next() {
        if !flags || !a.starts_with('-') || a == "-" {
            words.push(a);
            continue;
        }
        let mut value = || it.next().cloned().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--" => flags = false,
            "--id" => id = Some(value()?),
            "--app" => app = Some(value()?),
            "--kind" => kind = Some(value()?),
            "--progress" => progress = Some(value()?),
            "--title" => title = Some(value()?),
            _ => return Err(format!("unknown option {a}")),
        }
    }
    let id = id.unwrap_or_default();
    let (state, msg) = match words.as_slice() {
        [] => return Err("no state".into()),
        [s] => (*s, None),
        [s, m] => (*s, Some(m.to_string())),
        [_, _, extra, ..] => return Err(format!("one message only; quote it ({extra:?})")),
    };
    let state = match state {
        "clear"
            if msg.is_some()
                || app.is_some()
                || kind.is_some()
                || progress.is_some()
                || title.is_some() =>
        {
            return Err("clear takes only --id".into())
        }
        "clear" => return Ok((id, None)),
        "idle" => ProgState::Idle,
        "working" => ProgState::Working,
        "done" => ProgState::Done,
        "blocked" => ProgState::Blocked,
        "error" => ProgState::Error,
        other => return Err(format!("unknown state {other:?}")),
    };
    let kind = match kind.as_deref() {
        None => None,
        Some("permission") => Some(BlockKind::Permission),
        Some("question") => Some(BlockKind::Question),
        Some("auth") => Some(BlockKind::Auth),
        Some(k) => return Err(format!("unknown kind {k:?}")),
    };
    let progress = match progress {
        None => None,
        Some(p) => Some(
            p.parse::<u8>()
                .map_err(|_| format!("progress {p:?} is not 0 to 100"))?,
        ),
    };
    let record = Record {
        state,
        kind,
        progress,
        app,
        // An empty argument is no text, not a report the encoder refuses.
        title: title.filter(|t| !t.is_empty()),
        msg: msg.filter(|m| !m.is_empty()),
    };
    Ok((id, Some(record)))
}

#[cfg(test)]
#[path = "statuscli_tests.rs"]
mod tests;
