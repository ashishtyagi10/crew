//! A pane's OSC 7501 records and their lifetime rules (spec rev 0.4; the
//! parser is [`crate::osc7501`]).
//!
//! - Keyed by id, `""` being the root. A report replaces its record whole.
//! - `clear` removes the id and everything under it (`build` takes
//!   `build/test`, not `buildx`); with no id, everything.
//! - At most [`MAX_RECORDS`]: a report that would create one past it evicts
//!   the least recently UPDATED record.
//! - A new prompt (OSC 133 `A`) or the pane's process ending drops `working`
//!   and `blocked`; `done` and `error` stay until [`StatusSet::acknowledge`]
//!   (the user came back and pressed a key). RIS removes everything; DECSTR
//!   and screen switches don't touch it.
//!
//! Lives in the OSC sniffer, so a report, a prompt mark and a reset in one
//! chunk apply in the order they were written.

use crate::osc7501::{self, ProgState, Record, Report};
pub use change::StatusChange;

#[path = "progchange.rs"]
mod change;

/// The spec's cap (terminals must hold at least 64).
const MAX_RECORDS: usize = 256;
/// State changes kept between drains; the newest win.
const MAX_CHANGES: usize = 64;

#[derive(Default)]
pub struct StatusSet {
    /// `(id, record, last updated)`.
    records: Vec<(String, Record, u64)>,
    clock: u64,
    /// A report was applied since the last RIS: OSC 9;4 must no longer stand
    /// in for the root record (it would wipe `kind` and `msg`).
    seen: bool,
    changes: Vec<StatusChange>,
    reply: String,
}

impl StatusSet {
    /// The record for `id` (`""` = root).
    pub fn get(&self, id: &str) -> Option<&Record> {
        self.records.iter().find(|r| r.0 == id).map(|r| &r.1)
    }

    /// Every record, `(id, record)`.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Record)> {
        self.records.iter().map(|r| (r.0.as_str(), &r.1))
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// Whether any report was applied since the last full reset.
    pub fn seen(&self) -> bool {
        self.seen
    }

    /// `id`'s `app`, else its nearest ancestor's (root last).
    pub fn app_of(&self, id: &str) -> Option<&str> {
        let mut at = Some(id);
        while let Some(cur) = at {
            if let Some(app) = self.get(cur).and_then(|r| r.app.as_deref()) {
                return Some(app);
            }
            at = match cur.rsplit_once('/') {
                Some((parent, _)) => Some(parent),
                None if !cur.is_empty() => Some(""),
                None => None,
            };
        }
        None
    }

    /// One complete sequence body from the sniffer, `term` = terminator bytes.
    pub(crate) fn accept(&mut self, body: &[u8], term: usize) {
        match osc7501::parse(body, term) {
            Some(Report::Query) => self.reply.push_str(osc7501::REPLY),
            Some(Report::Set(id, record)) => self.set(id, record),
            Some(Report::Clear(id)) => {
                self.seen = true;
                self.remove(|rid| match &id {
                    None => true,
                    Some(id) => rid == id || under(rid, id),
                });
            }
            None => {}
        }
    }

    fn set(&mut self, id: String, record: Record) {
        self.seen = true;
        self.clock += 1;
        if let Some(r) = self.records.iter_mut().find(|r| r.0 == id) {
            let (before, same) = (Some(r.1.state), r.1 == record);
            *r = (id.clone(), record, self.clock);
            if !same {
                self.changed(id, before); // e.g. a new `msg`
            }
            return;
        }
        if self.records.len() >= MAX_RECORDS {
            let oldest = self.records.iter().enumerate().min_by_key(|(_, r)| r.2);
            if let Some((i, _)) = oldest {
                let (gone, rec, _) = self.records.remove(i);
                self.gone(gone, rec.state);
            }
        }
        self.records.push((id.clone(), record, self.clock));
        self.changed(id, None);
    }

    /// A new shell prompt (OSC 133 `A`).
    pub(crate) fn prompt(&mut self) {
        self.forget_live();
    }

    /// Drop `working` and `blocked`: the pane's process (or the foreground
    /// program that reported them) ended.
    pub fn forget_live(&mut self) {
        self.remove_states(&[ProgState::Working, ProgState::Blocked]);
    }

    /// Drop `done` and `error`: the user has seen them.
    pub fn acknowledge(&mut self) {
        self.remove_states(&[ProgState::Done, ProgState::Error]);
    }

    /// RIS: no records, and OSC 9;4 may speak for the root again.
    pub(crate) fn reset(&mut self) {
        self.remove(|_| true);
        self.seen = false;
    }

    /// Changes since the last call, oldest first.
    pub fn take_changes(&mut self) -> Vec<StatusChange> {
        std::mem::take(&mut self.changes)
    }

    /// The feature-detection replies owed to the program, drained.
    pub(crate) fn take_reply(&mut self) -> String {
        std::mem::take(&mut self.reply)
    }

    fn remove_states(&mut self, states: &[ProgState]) {
        let ids: Vec<String> = self
            .records
            .iter()
            .filter(|r| states.contains(&r.1.state))
            .map(|r| r.0.clone())
            .collect();
        self.remove(|id| ids.iter().any(|i| i == id));
    }

    fn remove(&mut self, gone: impl Fn(&str) -> bool) {
        let (out, keep) = std::mem::take(&mut self.records)
            .into_iter()
            .partition::<Vec<_>, _>(|r| gone(&r.0));
        self.records = keep;
        for (id, rec, _) in out {
            self.gone(id, rec.state);
        }
    }
}

/// `id` lies under `parent` (every id lies under the root, `""`).
fn under(id: &str, parent: &str) -> bool {
    parent.is_empty() || id.strip_prefix(parent).is_some_and(|r| r.starts_with('/'))
}

#[cfg(test)]
#[path = "progstatus_tests.rs"]
mod tests;
