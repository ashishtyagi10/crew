//! Program status (OSC 7501) on a live pane (child module of `pty`; the
//! records are [`crate::progstatus`]).

use super::PtyTerm;
use crate::progstatus::{StatusChange, StatusSet};

impl PtyTerm {
    /// What the pane's programs say they are doing (OSC 7501).
    pub fn status(&self) -> &StatusSet {
        self.core.status()
    }

    /// Program status changes since the last call, oldest first: for events
    /// and notifications.
    pub fn take_status_changes(&mut self) -> Vec<StatusChange> {
        self.core.status_mut().take_changes()
    }

    /// The foreground program ended: drop its `working`/`blocked` records.
    /// (The pane's own process ending does this by itself.)
    pub fn status_program_ended(&mut self) {
        self.core.status_mut().forget_live();
    }

    /// The user came back and pressed a key: drop `done`/`error`.
    pub fn status_acknowledge(&mut self) {
        self.core.status_mut().acknowledge();
    }
}

#[cfg(all(test, unix))]
#[path = "ptystatus_tests.rs"]
mod tests;
