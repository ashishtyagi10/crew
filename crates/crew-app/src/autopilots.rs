//! Every pane's autopilot, and what they share: the decider, the
//! "while you were away" count, the ledger path (split from `autopilot.rs`
//! for the line cap).
use std::collections::HashMap;

use crate::autopilot::{Autopilot, Decider};

/// Every pane's autopilot, by pane uid.
pub(crate) struct Autopilots {
    pub(crate) panes: HashMap<u32, Autopilot>,
    /// The decider in use; `None` is [`default_decider`]. A test seam.
    pub(crate) decider: Option<Decider>,
    /// What was answered while you were away, said when you are back.
    pub(crate) away: crate::autopilotback::Away,
    /// The ledger rows go to; `None` writes none (tests, by default).
    pub(crate) ledger: Option<std::path::PathBuf>,
    /// Autopilots turned off or done, kept so `/autopilot log` still shows
    /// what they did: the summary you come back to points there.
    pub(crate) retired: HashMap<u32, Autopilot>,
    /// The no-idle-sleep hold while any autopilot is on.
    pub(crate) awake: crate::autopilotawake::Awake,
}

impl Default for Autopilots {
    fn default() -> Self {
        Self {
            panes: HashMap::new(),
            decider: None,
            away: Default::default(),
            ledger: crate::autopilotrecord::default_ledger(),
            retired: HashMap::new(),
            awake: Default::default(),
        }
    }
}

impl Autopilots {
    /// Turn pane `uid`'s autopilot off, keeping its journal for the log.
    pub(crate) fn retire(&mut self, uid: u32) -> bool {
        let Some(ap) = self.panes.remove(&uid) else {
            return false;
        };
        self.retired.insert(uid, ap);
        true
    }

    pub(crate) fn decider(&self) -> Decider {
        self.decider.clone().unwrap_or_else(default_decider)
    }
}

/// The decider when no test set one: the model (`crate::autopilotprompt`).
pub(crate) fn default_decider() -> Decider {
    crate::autopilotprompt::live()
}
