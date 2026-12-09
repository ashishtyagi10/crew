//! `crew pane events`: follow what happens to panes until Ctrl+C
//! (docs/plan/pane-control.md, D5). Polls the ring every 250 ms from the
//! cursor the last answer gave, so no connection is held open.
//!
//! Without `-p` it follows every pane; `$CREW_PANE` is not the default, since
//! a stream of one's own pane is rarely what a script in it wants. A named
//! pane is followed by the `pane:N` the first answer resolves it to.
use std::io::Write;
use std::path::Path;
use std::time::Duration;

use crate::ipc_types::{Reply, Request, PROTOCOL_V};
use crate::ipcwire::Miss;
use crate::panecli::Line;
use crate::paneevents::PaneEvent;

const POLL: Duration = Duration::from_millis(250);

/// The exit code: only when the crew goes away (4), the pane is unknown (3),
/// or stdout closes (0, as `| head -1` expects).
pub(crate) fn run(l: &Line) -> i32 {
    if !l.words.is_empty() {
        return crate::panecli::usage("events takes its PANE as -p PANE");
    }
    let path =
        crate::panecli::socket_for(l.instance.as_deref(), std::env::var("CREW_INSTANCE").ok());
    follow(&path, l, &mut std::io::stdout().lock(), None)
}

/// Poll and print until something ends it; `polls` caps the loop for tests.
pub(crate) fn follow(path: &Path, l: &Line, out: &mut impl Write, polls: Option<usize>) -> i32 {
    let mut pane = l.pane.clone();
    let mut after = None;
    for n in 0.. {
        if polls.is_some_and(|p| n >= p) {
            return 0;
        }
        if n > 0 {
            std::thread::sleep(POLL);
        }
        let req = Request::PaneEvents {
            v: PROTOCOL_V,
            after,
            pane: pane.clone(),
            all: l.all,
        };
        match crate::ipcwire::call(path, &req) {
            Ok(Reply::PaneEvents {
                pane: resolved,
                events,
                next,
                dropped,
            }) => {
                pane = resolved.or(pane);
                after = Some(next);
                if dropped > 0 {
                    eprintln!("crew pane events: {dropped} events were missed");
                }
                if print(out, &events, l.json).is_err() {
                    return 0;
                }
            }
            other => return ended(other, l),
        }
    }
    0
}

/// Write each event as a line; an error means the reader went away.
fn print(out: &mut impl Write, events: &[PaneEvent], json: bool) -> std::io::Result<()> {
    for e in events {
        match json {
            true => out.write_all(crate::panecli_out::json(e).as_bytes())?,
            false => writeln!(out, "{}", line(e))?,
        }
    }
    out.flush()
}

/// `pane:3 command_finished cmd=cargo code=1`.
pub(crate) fn line(e: &PaneEvent) -> String {
    let v = serde_json::to_value(e).unwrap_or_default();
    let mut s = format!("{} {}", e.pane, v["type"].as_str().unwrap_or("?"));
    if let Some(fields) = v.as_object() {
        for (k, val) in fields {
            if matches!(k.as_str(), "seq" | "ms" | "pane" | "type") {
                continue;
            }
            match val {
                serde_json::Value::String(t) if !t.contains(' ') && !t.is_empty() => {
                    s += &format!(" {k}={t}")
                }
                serde_json::Value::String(t) => s += &format!(" {k}={t:?}"),
                serde_json::Value::Null => {}
                other => s += &format!(" {k}={other}"),
            }
        }
    }
    s
}

/// The stream stopped on something other than events.
fn ended(got: Result<Reply, Miss>, l: &Line) -> i32 {
    let (text, code) = crate::panecli::outcome(got, l);
    eprintln!("{text}");
    code.max(1)
}

#[cfg(all(test, unix))]
#[path = "panecli_events_tests.rs"]
mod tests;
