//! The changes a [`StatusSet`] reports (child module of `progstatus`).

use super::{StatusSet, MAX_CHANGES};
use crate::osc7501::{ProgState, Record};

/// A record created, removed or changed (`before == after` when only its
/// other keys moved, such as a second `blocked` with a new `msg`; an
/// identical re-report is no change). `None` is "no record". `record` is
/// the record as this change left it, its `app` inherited when it sent
/// none, so a later report in the same chunk can't stand in for it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StatusChange {
    pub id: String,
    pub before: Option<ProgState>,
    pub after: Option<ProgState>,
    pub record: Option<Record>,
}

impl StatusSet {
    /// `id` now holds a record it did not hold before, or a different one.
    pub(super) fn changed(&mut self, id: String, before: Option<ProgState>) {
        let mut record = self.get(&id).cloned();
        if let Some(r) = record.as_mut().filter(|r| r.app.is_none()) {
            r.app = self.app_of(&id).map(str::to_string);
        }
        let after = record.as_ref().map(|r| r.state);
        self.push(StatusChange {
            id,
            before,
            after,
            record,
        });
    }

    /// `id`'s record, last in state `was`, is gone.
    pub(super) fn gone(&mut self, id: String, was: ProgState) {
        let (before, after, record) = (Some(was), None, None);
        self.push(StatusChange {
            id,
            before,
            after,
            record,
        });
    }

    fn push(&mut self, change: StatusChange) {
        self.changes.push(change);
        let over = self.changes.len().saturating_sub(MAX_CHANGES);
        self.changes.drain(..over);
    }
}
