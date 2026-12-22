//! "While you were away": what autopilot did in the time you were gone,
//! said once when you are back (plan D7). Back is the first tick that no
//! longer reads as away, so a click back into the window counts as much as
//! a key.
use std::collections::BTreeMap;

/// Answers given while you were away, by pane uid.
#[derive(Debug, Default)]
pub(crate) struct Away {
    was: bool,
    answers: BTreeMap<u32, usize>,
}

impl Away {
    pub(crate) fn answered(&mut self, uid: u32) {
        *self.answers.entry(uid).or_default() += 1;
    }

    /// Fold in whether you are away now: the line to show when you have
    /// just come back to answers, else `None`.
    pub(crate) fn look(&mut self, away: bool) -> Option<String> {
        let back = self.was && !away;
        self.was = away;
        if !back || self.answers.is_empty() {
            return None;
        }
        let n: usize = self.answers.values().sum();
        let panes = self.answers.len();
        self.answers.clear();
        Some(format!(
            "while you were away, autopilot answered {} in {} \u{2014} /autopilot log shows each",
            crate::wording::count(n, "time"),
            crate::wording::count(panes, "pane"),
        ))
    }
}

impl crate::app::CrewApp {
    /// Say what autopilot did, once, when you have just come back; and let
    /// a closed pane's retired journal go.
    pub(crate) fn autopilot_back(&mut self, away: bool) {
        if let Some(line) = self.autopilot.away.look(away) {
            self.set_status(line);
        }
        let panes = &self.panes;
        (self.autopilot.retired).retain(|uid, _| panes.iter().any(|p| p.uid == *uid));
        let on = !self.autopilot.panes.is_empty();
        self.autopilot.awake.hold(on);
    }
}

#[cfg(test)]
#[path = "autopilotback_tests.rs"]
mod tests;
