//! Saving the session as it changes, not only at quit — so a crash, a kill
//! or a power loss leaves `/restore` something to bring back.
//!
//! Each event-loop wake hashes what a save would record about the panes
//! (which panes, their kind, folder, label, name, tab and whether they are
//! minimized). A change marks the session dirty; a dirty session is written
//! at once, then at most once every [`EVERY_MS`]. The hash is cheap — no
//! process lookups — and the write is one small file, so this never holds
//! up the winit thread. A shell's `cd` that no OSC 7 reported is not seen
//! here; quitting still records it, as before.
use std::hash::{Hash, Hasher};

use super::Crew;
use crate::app::CrewApp;

/// The fewest milliseconds between two live saves.
pub(crate) const EVERY_MS: u64 = 2_000;

/// When the live file was last written, and what it was written from.
#[derive(Default, Debug)]
pub(crate) struct AutoSave {
    /// The pane signature as of the last write (`None`: never written).
    saved: Option<u64>,
    last_ms: u64,
    /// Where a test's saves go; tests never touch the real session file.
    #[cfg(test)]
    pub(crate) file: Option<std::path::PathBuf>,
}

impl AutoSave {
    /// Whether a session with signature `sig` should be written at `now`.
    pub(crate) fn due(&self, sig: u64, now: u64) -> bool {
        self.saved != Some(sig)
            && (self.saved.is_none() || now.saturating_sub(self.last_ms) >= EVERY_MS)
    }

    pub(crate) fn wrote(&mut self, sig: u64, now: u64) {
        self.saved = Some(sig);
        self.last_ms = now;
    }
}

/// What a save would record about one window's panes, hashed.
pub(crate) fn signature(app: &CrewApp, h: &mut impl Hasher) {
    for p in &app.panes {
        std::mem::discriminant(&p.content).hash(h);
        (p.uid, &p.label, &p.name, &p.dir, p.hidden).hash(h);
        (app.tabs.pos(p.tab), app.tabs.name(p.tab)).hash(h);
        crate::sessionresumepick::signature(app, p, h);
    }
}

impl Crew {
    /// The live session file — in a test, only the one it set.
    pub(super) fn session_file(&self) -> Option<std::path::PathBuf> {
        #[cfg(test)]
        return self.autosave.file.clone();
        #[cfg(not(test))]
        crate::sessionfile::live_path()
    }

    /// Write the live session file if the panes changed and the last write
    /// is [`EVERY_MS`] old. Not during a `/restart`: the fresh process owns
    /// the file from there.
    pub(super) fn autosave(&mut self, now: u64) {
        if self.restarting {
            return;
        }
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for c in &self.canvases {
            c.panes.len().hash(&mut h);
            signature(c, &mut h);
        }
        let sig = h.finish();
        if self.autosave.due(sig, now) {
            self.save_all();
            self.autosave.wrote(sig, now);
        }
    }
}

#[cfg(test)]
#[path = "autosave_tests.rs"]
mod tests;
