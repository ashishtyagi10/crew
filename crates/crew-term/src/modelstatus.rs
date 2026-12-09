//! Program status (OSC 7501) on the terminal core and the headless model
//! (child module of `model`; the records are [`crate::progstatus`]).

use super::{HeadlessTerm, TermCore};
use crate::progstatus::{StatusChange, StatusSet};

impl TermCore {
    pub(crate) fn status(&self) -> &StatusSet {
        &self.osc7.status
    }

    pub(crate) fn status_mut(&mut self) -> &mut StatusSet {
        &mut self.osc7.status
    }
}

impl HeadlessTerm {
    /// What the fed program says it is doing (OSC 7501).
    pub fn status(&self) -> &StatusSet {
        self.core.status()
    }

    /// Program status changes since the last call.
    pub fn take_status_changes(&mut self) -> Vec<StatusChange> {
        self.core.status_mut().take_changes()
    }

    /// The foreground program ended: drop `working`/`blocked`.
    pub fn status_program_ended(&mut self) {
        self.core.status_mut().forget_live();
    }

    /// The user came back and pressed a key: drop `done`/`error`.
    pub fn status_acknowledge(&mut self) {
        self.core.status_mut().acknowledge();
    }
}

#[cfg(test)]
#[path = "modelstatus_tests.rs"]
mod tests;
