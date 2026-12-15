//! Session snapshot persistence: each restorable pane (shell, Far, /crew
//! chat, file viewer) is saved to `session.toml` as panes change and at quit,
//! and the next launch moves that file to where `/restore` (see
//! `sessionrestore`, `sessionfile`) reads it. Pull-based on
//! purpose — startup keeps the welcome state, and the snapshot is only
//! spent when asked.
//!
//! Format v2 is a `[[panes]]` list of `kind` (+ `dir` where it applies);
//! v1 files (a bare `dirs` array of shell cwds, v0.5.73–74) still load.
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Most panes a snapshot keeps (and `/restore` reopens) per tab — the grid's
/// full-tile cap, so a restore never lands panes straight in the minimized
/// strip — and the most tabs' worth of them in all.
pub(crate) const MAX_PANES: usize = 6;
const MAX_TOTAL: usize = MAX_PANES * 6;

/// A filter keeping the first [`MAX_PANES`] of each window's tab.
fn per_tab() -> impl FnMut(&SavedPane) -> bool {
    let mut seen = std::collections::HashMap::new();
    move |sp| {
        let n: &mut usize = seen.entry((sp.window, sp.tab)).or_default();
        *n += 1;
        *n <= MAX_PANES
    }
}

/// One restorable pane. `kind` is an open string so a newer file read by an
/// older build skips unknown kinds instead of failing the whole load.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub(crate) struct SavedPane {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dir: Option<String>,
    /// Minimized into the left nav when saved — restored the same way.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub min: bool,
    /// `far` only: `dir` holds an rclone `remote:path` address (its panel's
    /// `Location::rclone_addr()`), not a local filesystem path. Absent —
    /// e.g. every session file from before Task 12 — means local, so old
    /// files keep loading exactly as before.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub remote: bool,
    /// Which crew WINDOW this pane was in — `0` for the first, which is also
    /// what every session file written before there could be a second one
    /// says by omission, so an old file restores into one window exactly as
    /// it always did.
    #[serde(default, skip_serializing_if = "crate::sessionsave::is_zero")]
    pub window: usize,
    /// Which tab of its window it was in, counted from `0` (the first, and
    /// what every file from before tabs says by omission) — and that tab's
    /// `/tab rename` name, if it had one.
    #[serde(default, skip_serializing_if = "crate::sessionsave::is_zero")]
    pub tab: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab_name: Option<String>,
    /// Its `pane:N` id when saved — kept so a resumed program can be matched
    /// to the pane it came from. A restored pane gets a fresh one.
    #[serde(default, skip_serializing_if = "crate::sessionsave::is_zero_u32")]
    pub uid: u32,
    /// Its routing label and its `/name` (put back on a resumed pane).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The program to bring back in it ([`crate::sessionresume`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume: Option<crate::sessionresume::SavedResume>,
}

/// `serde` skip helper: a pane in the first window says nothing about it.
pub(crate) fn is_zero(n: &usize) -> bool {
    *n == 0
}
pub(crate) fn is_zero_u32(n: &u32) -> bool {
    *n == 0
}

impl SavedPane {
    fn of(kind: &str, dir: Option<String>) -> Self {
        SavedPane {
            kind: kind.into(),
            dir,
            ..Default::default()
        }
    }
    pub(crate) fn shell(dir: String) -> Self {
        Self::of("shell", Some(dir))
    }
    pub(crate) fn far(dir: String) -> Self {
        Self::of("far", Some(dir))
    }
    /// A Far pane whose active panel was browsing an rclone remote —
    /// `addr` is that panel's `Location::rclone_addr()` (`remote:sub/path`).
    pub(crate) fn far_remote(addr: String) -> Self {
        SavedPane {
            remote: true,
            ..Self::of("far", Some(addr))
        }
    }
    pub(crate) fn crew() -> Self {
        Self::of("crew", None)
    }
    /// A todo pane — its list lives in the global store, so presence is all
    /// the snapshot needs.
    pub(crate) fn todo() -> Self {
        Self::of("todo", None)
    }
    /// A file-viewer pane. `dir` carries the **full resolved path** of the
    /// file it had open — not a cwd-relative one, since the cwd at restore
    /// time may not be the cwd it was opened from.
    pub(crate) fn view(path: String) -> Self {
        Self::of("view", Some(path))
    }

    /// Restorable: known kind, and dir-backed kinds still have their
    /// directory (a viewer, its file). `exists` is a real filesystem check
    /// in production; injected in tests so the rule can be pinned without
    /// touching disk. A remote Far pane's `dir` is an rclone address rather
    /// than a filesystem path, so it's restorable whenever non-empty —
    /// there's no cheap local check (that would mean shelling out to
    /// `rclone`), and a stale/renamed remote simply fails on the listing
    /// `begin_list` kicks off, same as any other rclone error.
    pub(crate) fn restorable_with(&self, exists: impl Fn(&Path) -> bool) -> bool {
        match self.kind.as_str() {
            "far" if self.remote => self.dir.as_deref().is_some_and(|d| !d.is_empty()),
            "shell" | "far" | "view" => self.dir.as_deref().is_some_and(|d| exists(Path::new(d))),
            "crew" | "todo" => true,
            _ => false,
        }
    }

    /// `restorable_with` wired to the real filesystem: directories for
    /// `shell` and local `far`, a plain file for `view`.
    pub(crate) fn restorable(&self) -> bool {
        match self.kind.as_str() {
            "view" => self.restorable_with(|p| p.is_file()),
            _ => self.restorable_with(|p| p.is_dir()),
        }
    }
}

#[derive(Serialize, Deserialize, Default)]
pub(crate) struct Session {
    /// v1 (v0.5.73–74): bare shell cwds. Read-only compat — never written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dirs: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub panes: Vec<SavedPane>,
}

/// The session `/restore` reopens: the last run's, `session.prev.toml`
/// ([`crate::sessionfile`]). This run's live saves go to `session.toml`.
pub(crate) fn path() -> Option<PathBuf> {
    crate::sessionfile::prev_path()
}

/// Persist `panes` (deduped in order, capped), atomically and privately.
/// An empty list writes an empty file rather than none, so a run that closed
/// all its panes rotates in as "nothing to restore" instead of leaving an
/// older session on offer.
pub(crate) fn save_at(p: Option<PathBuf>, panes: Vec<SavedPane>) {
    let Some(p) = p else { return };
    let mut seen = std::collections::HashSet::new();
    let panes: Vec<SavedPane> = panes
        .into_iter()
        .filter(|sp| seen.insert(dedupe_key(sp)))
        .filter(per_tab())
        .take(MAX_TOTAL)
        .collect();
    if let Ok(s) = toml::to_string(&Session {
        dirs: Vec::new(),
        panes,
    }) {
        let _ = crate::sessionfile::write_private(&p, &s);
    }
}

/// The saved panes that are still restorable — deduped and capped HERE too,
/// not just on save: the file is user-editable, and a hostile/fat one must
/// not fork dozens of processes on the winit thread.
pub(crate) fn load_at(p: Option<PathBuf>) -> Vec<SavedPane> {
    let Some(p) = p else { return Vec::new() };
    let Ok(text) = std::fs::read_to_string(&p) else {
        return Vec::new();
    };
    let s: Session = toml::from_str(&text).unwrap_or_default();
    let panes = if s.panes.is_empty() {
        s.dirs.into_iter().map(SavedPane::shell).collect()
    } else {
        s.panes
    };
    let mut seen = std::collections::HashSet::new();
    panes
        .into_iter()
        .filter(SavedPane::restorable)
        .filter(|sp| seen.insert(dedupe_key(sp)))
        .filter(per_tab())
        .take(MAX_TOTAL)
        .collect()
}

/// What makes two saved panes "the same one twice".
///
/// The WINDOW is part of it. Without it, two windows each holding a shell in
/// the same directory — which is what happens the moment you open a second
/// window and start working in the same project — save as one pane and
/// restore as one window. Found by planting a two-window session and
/// counting the windows that came back: there was one.
///
/// The RESUME command is part of it too: two Claude panes in one folder are
/// two sessions to bring back, while two plain shells there are still one.
type Key = (String, Option<String>, bool, bool, usize, usize);
fn dedupe_key(sp: &SavedPane) -> (Key, Option<Vec<String>>) {
    let sp = sp.clone();
    let resume = sp.resume.map(|r| r.argv);
    (
        (sp.kind, sp.dir, sp.min, sp.remote, sp.window, sp.tab),
        resume,
    )
}

/// How many panes the current snapshot would reopen — drives the welcome
/// screen's `/restore` hint. One small file read; called once at startup.
pub(crate) fn saved_count() -> usize {
    load_at(path()).len()
}

#[cfg(test)]
#[path = "sessionsave_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "sessionsave_window_tests.rs"]
mod window_tests;
