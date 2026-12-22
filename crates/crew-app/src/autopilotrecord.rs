//! Every autopilot answer, hand-off and finish, said where you will look
//! (plan D7): the `crew pane events` stream, the append-only ledger
//! (`crew ledger`, `/tools`), and the count the "while you were away" line
//! reports. The words come from a model reading an untrusted screen, so each
//! is cleaned and cut before it is written anywhere.
use std::path::PathBuf;

use crew_plugin::ledger::{Ledger, Record};

use crate::app::CrewApp;
use crate::paneevents::{clean, Kind};

/// The most a ledger note carries: the ledger's rows reach the phone
/// (`daemon/ledgerchat.rs`), so a note is a line, not the dialog.
const NOTE_MAX: usize = 160;

/// What happened.
pub(crate) enum Rec {
    Answered { keys: bool, did: String },
    Handoff { why: String },
    Done { why: String },
}

/// Where autopilot's ledger rows go: the real ledger, except under test,
/// where no path is set unless a test sets one, so the test suite never
/// writes to the user's audit trail.
pub(crate) fn default_ledger() -> Option<PathBuf> {
    match cfg!(test) {
        true => None,
        false => Some(crew_plugin::ledger::default_path()),
    }
}

impl CrewApp {
    pub(crate) fn autopilot_record(&mut self, uid: u32, asked: &str, rec: Rec) {
        let asked = clean(asked);
        let (kind, tool, decision, outcome, note) = match rec {
            Rec::Answered { keys, did } => {
                let did = clean(&did);
                self.autopilot.away.answered(uid);
                let tool = if keys {
                    "autopilot:keys"
                } else {
                    "autopilot:say"
                };
                let note = format!("{asked} \u{2192} {did}");
                let kind = Kind::AutopilotAnswered {
                    asked: asked.clone(),
                    did,
                };
                (kind, tool, "allow", "ran", note)
            }
            Rec::Handoff { why } => {
                let why = clean(&why);
                let note = format!("{asked} \u{2192} left for you: {why}");
                let kind = Kind::AutopilotHandoff {
                    asked: asked.clone(),
                    why,
                };
                (kind, "autopilot:handoff", "ask", "", note)
            }
            Rec::Done { why } => {
                let why = clean(&why);
                let note = format!("goal met: {why}");
                (
                    Kind::AutopilotDone { why },
                    "autopilot:done",
                    "allow",
                    "ran",
                    note,
                )
            }
        };
        self.pane_notes.push((uid, kind));
        let over = self.pane_notes.len().saturating_sub(crate::paneevents::CAP);
        self.pane_notes.drain(..over);
        let Some(path) = self.autopilot.ledger.clone() else {
            return;
        };
        let r = Record {
            ts_ms: crew_plugin::ledger::now_ms(),
            tool: tool.into(),
            tier: "reversible".into(),
            requester: format!("autopilot:{}", crate::paneaddr::format(uid)),
            decision: decision.into(),
            outcome: outcome.into(),
            note: cut(&note, NOTE_MAX),
        };
        // Off the GUI thread: a slow disk must not hold a frame.
        std::thread::spawn(move || drop(Ledger::at(path).append(&r)));
    }
}

/// `s` cut to `max` characters, with an ellipsis when it was longer.
fn cut(s: &str, max: usize) -> String {
    match s.chars().count() > max {
        true => s.chars().take(max - 1).chain(['\u{2026}']).collect(),
        false => s.to_string(),
    }
}

#[cfg(test)]
#[path = "autopilotrecord_tests.rs"]
mod tests;
