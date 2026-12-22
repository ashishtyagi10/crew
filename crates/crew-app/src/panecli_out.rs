//! What `crew pane` prints for a reply, and its exit code (split from
//! `panecli` for the line cap).
use crate::ipc_types::Reply;
use crate::ipcwire::Miss;
use crate::panecli::Line;

pub(crate) const USAGE: &str = "usage:
  crew pane ls [--json]                         (id, name, state: working, waiting, done…)
  crew pane send [-p PANE] [--submit] [TEXT…]   (no TEXT: read stdin)
  crew pane keys [-p PANE] KEY…                 (ctrl+c, enter, up, shift+tab, f5, a)
  crew pane capture [PANE] [--scrollback|--last-command] [--unwrap] [--trim]
                    [--lines N] [--json]
  crew pane run [-p PANE] [--label L] [--here|--tab|--hidden] [--focus] [--cwd DIR]
                [--close] [--shell none] [--wait [--for DUR]] [--json] [--] CMD…
  crew pane wait PANE [--for DUR] [--json]      (exits with CMD's code; 124 on --for)
  crew pane events [-p PANE] [--all] [--json]   (until Ctrl+C; --all adds focus moves)
  crew pane status [PANE] [--json]              (what its programs said, OSC 7501)
  crew pane resume [PANE] [--json]              (what its programs asked to restart as, OSC 7577)
  crew pane focus PANE                          (its window, its tab, the keyboard)
  crew pane label -p PANE TEXT… | --clear       (a pane's /name still titles it)
  crew pane close PANE…                         (no busy confirm; all found or none closed)
  crew pane autopilot -p PANE GOAL… | -p PANE --off | [PANE] [--json]
                                                (answer its agent while you are away)
  crew pane --help                              (this text)
PANE is pane:N, a name or label, or p0 / w1p0. Without one: $CREW_PANE, else
the focused pane; wait, focus, label and close need one named. --instance ID
reaches another crew (then $CREW_PANE is not used).
exit: 0 ok, 1 the act failed, 2 bad command line, 3 no such pane or more than
one, 4 crew not running or older than this command.";

/// What one exchange prints, and the exit code.
pub(crate) fn outcome(got: Result<Reply, Miss>, l: &Line) -> (String, i32) {
    let reply = match got {
        Ok(r) => r,
        Err(Miss::NotRunning) => return ("crew pane: no crew running".into(), 4),
        Err(Miss::NoReply) => {
            let why =
                "crew pane: crew hung up without a reply (it quit, or is older than this command)";
            return (why.into(), 4);
        }
    };
    match reply {
        Reply::Autopilot { pane, card } => crate::autopilotcli::outcome(&pane, card, l),
        Reply::Roster { panes } if l.json => (json(&panes), 0),
        Reply::Roster { panes } => (crate::askrender::render_roster(&panes) + "\n", 0),
        Reply::Text {
            pane,
            text,
            dropped,
        } => {
            let text = last_lines(&text, l.lines);
            let text = if l.trim { trimmed(&text) } else { text };
            match l.json {
                true => (
                    json(&serde_json::json!({"pane": pane, "text": text, "dropped": dropped})),
                    0,
                ),
                false if text.is_empty() || text.ends_with('\n') => (text, 0),
                false => (text + "\n", 0),
            }
        }
        // `run` says which pane it opened: what `wait` and the rest take.
        Reply::Done { pane } if l.verb == "run" && l.json => {
            (json(&serde_json::json!({ "pane": pane })), 0)
        }
        Reply::Done { pane } if l.verb == "run" => (pane + "\n", 0),
        Reply::Done { .. } => (String::new(), 0),
        Reply::Status { pane, records } if l.json => (
            json(&serde_json::json!({"pane": pane, "records": records})),
            0,
        ),
        Reply::Status { records, .. } => (status_lines(&records), 0),
        Reply::Resume {
            pane,
            records,
            warnings,
        } if l.json => (
            json(&serde_json::json!({"pane": pane, "records": records, "warnings": warnings})),
            0,
        ),
        Reply::Resume {
            records, warnings, ..
        } => {
            let warned: String = warnings.iter().map(|w| format!("warning: {w}\n")).collect();
            (warned + &crate::paneresumecards::lines(&records), 0)
        }
        Reply::NoPane {
            message,
            candidates,
        } => (no_pane_text(&message, &candidates), 3),
        Reply::Failed { message } if message.starts_with(crate::ipcwire::UNKNOWN) => {
            (format!("crew pane: {message}"), 4)
        }
        Reply::Failed { message } => (format!("crew pane: {message}"), 1),
        other => (format!("crew pane: unexpected reply {other:?}"), 1),
    }
}

/// One line per status record: id (`-` for the root), state, then what
/// it said, each only when said.
pub(crate) fn status_lines(records: &[crate::ipc_types::StatusCard]) -> String {
    let mut out = String::new();
    for r in records {
        let id = if r.id.is_empty() { "-" } else { &r.id };
        let mut line = format!("{id}\t{}", r.state);
        let parts = [
            r.kind.clone(),
            r.progress.map(|p| format!("{p}%")),
            r.app.clone(),
            r.msg.clone(),
        ];
        for part in parts.into_iter().flatten() {
            line.push('\t');
            line.push_str(&part);
        }
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// `value` as one JSON line.
pub(crate) fn json(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).unwrap_or_default() + "\n"
}

/// The last `n` lines of `text` (all of it for `None`).
fn last_lines(text: &str, n: Option<usize>) -> String {
    match n {
        None => text.to_string(),
        Some(n) => {
            let lines: Vec<&str> = text.lines().collect();
            lines[lines.len().saturating_sub(n)..].join("\n")
        }
    }
}

/// `--trim`: blank (or whitespace-only) lines at both ends dropped, and
/// every line right-trimmed. A crew already sends the screen and the
/// scrollback right-trimmed; the last command's output and the start are not.
pub(crate) fn trimmed(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    let first = lines.iter().position(|l| !l.is_empty());
    let last = lines.iter().rposition(|l| !l.is_empty());
    match (first, last) {
        (Some(a), Some(b)) => lines[a..=b].join("\n"),
        _ => String::new(),
    }
}

/// A `NoPane` reply as text, with the ids that would have worked.
pub(crate) fn no_pane_text(message: &str, candidates: &[String]) -> String {
    match candidates.is_empty() {
        true => format!("NO_PANE: {message}"),
        false => format!("NO_PANE: {message}: {}", candidates.join(", ")),
    }
}

#[cfg(test)]
#[path = "panecli_out_tests.rs"]
mod tests;
