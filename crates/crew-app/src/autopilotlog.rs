//! What autopilot did in one pane, kept for you to read when you are back
//! (plan D7): when, what was asked, what it did. The decider is shown only
//! the "what it did" half ([`Journal::history`]): times and the dialog's
//! words would be noise in its prompt.
use std::collections::VecDeque;

use crate::autopilotask::Ask;
use crate::autopilotturn::Moment;

/// Lines a pane's journal keeps.
const KEEP: usize = 50;

/// One thing autopilot did.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Entry {
    /// Wall-clock milliseconds, for the reader.
    pub(crate) ms: u64,
    /// What the pane was asking, in a few words ([`asked`]).
    pub(crate) asked: String,
    /// What autopilot did: "pressed 1", "said …", "left for you: …".
    pub(crate) did: String,
}

/// A pane's autopilot journal.
#[derive(Debug, Default)]
pub(crate) struct Journal {
    entries: VecDeque<Entry>,
    /// Answers since autopilot was turned on (the card's count); the
    /// entries drop off, this does not.
    pub(crate) answers: usize,
}

impl Journal {
    pub(crate) fn note(&mut self, asked: &str, did: String) {
        if self.entries.len() == KEEP {
            self.entries.pop_front();
        }
        let ms = crate::chattime::unix_now_ms();
        let asked = asked.to_string();
        self.entries.push_back(Entry { ms, asked, did });
    }

    /// The decider's view: what autopilot did, oldest first.
    pub(crate) fn history(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.did.clone()).collect()
    }

    /// Every entry as `/autopilot log` shows it, oldest first.
    pub(crate) fn lines(&self) -> Vec<String> {
        self.entries.iter().map(line).collect()
    }

    pub(crate) fn last(&self) -> Option<&Entry> {
        self.entries.back()
    }
}

/// What the pane is asking, in a few words: the reader's half of a line.
pub(crate) fn asked(moment: Option<Moment>, ask: Option<&Ask>) -> String {
    match (moment, ask) {
        (Some(Moment::TurnEnded), _) => "its turn ended".into(),
        (_, Some(Ask::Command(c))) => format!("to run `{}`", one_line(c)),
        (_, Some(Ask::Edit(p))) => format!("to edit {}", one_line(p)),
        (_, Some(Ask::Opaque)) => "a permission crew cannot read".into(),
        (_, Some(Ask::Question)) => "a question".into(),
        (_, Some(Ask::Secret)) => "a password or code".into(),
        (_, None) => String::new(),
    }
}

/// `s` on one line, cut to 80 characters: a journal line, not a listing.
fn one_line(s: &str) -> String {
    let flat: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    match flat.chars().count() > 80 {
        true => flat.chars().take(79).chain(['\u{2026}']).collect(),
        false => flat,
    }
}

/// One journal line as `/autopilot log` shows it: local `HH:MM:SS`, then
/// what was asked and what autopilot did.
pub(crate) fn line(e: &Entry) -> String {
    let at = chrono::DateTime::from_timestamp_millis(e.ms as i64)
        .map(|t| {
            t.with_timezone(&chrono::Local)
                .format("%H:%M:%S")
                .to_string()
        })
        .unwrap_or_default();
    match e.asked.is_empty() {
        true => format!("{at}  {}", e.did),
        false => format!("{at}  {} \u{2192} {}", e.asked, e.did),
    }
}

/// The whole `/autopilot log` page for one pane.
pub(crate) fn listing(title: &str, goal: &str, paused: Option<&str>, j: &Journal) -> String {
    let mut out = format!("autopilot \u{b7} {title}\ngoal: {goal}\n");
    if let Some(why) = paused {
        out += &format!("paused: {why}\n");
    }
    out += &format!("{} answers since it was turned on\n\n", j.answers);
    if j.entries.is_empty() {
        out += "nothing yet\n";
    }
    for l in j.lines() {
        out += &l;
        out.push('\n');
    }
    out
}

#[cfg(test)]
#[path = "autopilotlog_tests.rs"]
mod tests;
