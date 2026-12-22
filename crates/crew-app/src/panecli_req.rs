//! The request a `crew pane` line sends (split from [`crate::panecli`] for
//! the line cap).
use std::io::{IsTerminal, Read};

use crate::ipc_types::{Request, PROTOCOL_V};
use crate::panecli::{target, Line};
use crate::paneops::{CaptureWhat, PaneAct};

/// The request a line sends, or why the line is wrong.
pub(crate) fn request(l: &Line) -> Result<Request, String> {
    let v = PROTOCOL_V;
    let pane = target(l, std::env::var("CREW_PANE").ok());
    let act = match l.verb.as_str() {
        "ls" => return Ok(Request::Panes { v }),
        "send" => {
            let text = send_text(&l.words)?;
            // Nothing to type and no Enter to press: a mistake, not a no-op.
            if text.is_empty() && !l.submit {
                return Err("nothing to send".into());
            }
            PaneAct::Send {
                text,
                submit: l.submit,
            }
        }
        "keys" if l.words.is_empty() => return Err("keys needs at least one KEY".into()),
        "keys" => {
            // Every name checked here too, so a typo is a command-line error.
            for k in &l.words {
                crate::panekeys::parse(k)?;
            }
            PaneAct::Keys {
                keys: l.words.clone(),
            }
        }
        "capture" | "status" | "resume" if l.words.len() > 1 => {
            return Err(format!("{} takes one PANE", l.verb))
        }
        "capture" | "status" | "resume" => {
            let pane = l.words.first().cloned().or(pane);
            let act = match l.verb.as_str() {
                "status" => PaneAct::Status,
                "resume" => PaneAct::Resume,
                _ => PaneAct::Capture {
                    what: l.what.unwrap_or(CaptureWhat::Screen),
                    unwrap: l.unwrap,
                },
            };
            return Ok(Request::Pane { v, pane, act });
        }
        "run" => PaneAct::Run(crate::panecli_run::spec(l)?),
        "wait" | "focus" => {
            let pane = crate::panecli_run::wait_target(l)?;
            let act = match l.verb.as_str() {
                "wait" => PaneAct::Wait,
                _ => PaneAct::Focus,
            };
            return Ok(Request::Pane {
                v,
                pane: Some(pane),
                act,
            });
        }
        "close" => return close(l),
        "label" => return label(l),
        "autopilot" => return crate::autopilotcli::request(l, pane),
        other => return Err(format!("unknown verb `{other}`")),
    };
    Ok(Request::Pane { v, pane, act })
}

/// `close PANE…`: every pane named outright, never the focused one by
/// default (that is the user's).
fn close(l: &Line) -> Result<Request, String> {
    let mut all: Vec<String> = l.pane.iter().cloned().collect();
    all.extend(l.words.iter().cloned());
    if all.is_empty() {
        return Err("close needs a PANE".into());
    }
    let first = all.remove(0);
    Ok(Request::Pane {
        v: PROTOCOL_V,
        pane: Some(first),
        act: PaneAct::Close { also: all },
    })
}

/// `label -p PANE TEXT…` or `label -p PANE --clear`. The pane is named with
/// `-p`, as for `send`: a positional one would be ambiguous with TEXT.
fn label(l: &Line) -> Result<Request, String> {
    let pane = l.pane.clone().ok_or("label needs -p PANE")?;
    let text = l.words.join(" ");
    let text = match (text.trim().is_empty(), l.clear) {
        (true, true) => None,
        (false, false) => Some(text.trim().to_string()),
        (true, false) => return Err("label needs TEXT, or --clear".into()),
        (false, true) => return Err("label takes TEXT or --clear, not both".into()),
    };
    crate::panelabel::check(text.as_deref())?;
    Ok(Request::Pane {
        v: PROTOCOL_V,
        pane: Some(pane),
        act: PaneAct::Label { text },
    })
}

/// TEXT from the words, else stdin, never a terminal: that would wait forever.
fn send_text(words: &[String]) -> Result<String, String> {
    if !words.is_empty() {
        return Ok(words.join(" "));
    }
    if std::io::stdin().is_terminal() {
        return Err("send needs TEXT, or text piped in".into());
    }
    let mut s = String::new();
    std::io::stdin()
        .read_to_string(&mut s)
        .map_err(|e| format!("reading stdin: {e}"))?;
    Ok(s)
}
