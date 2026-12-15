//! Rex's "never tries twice" for `/restore` (resume plan A6).
//!
//! Before a single pane spawns, `/restore` writes `tried = true` on every
//! saved resume in `session.prev.toml`. If a resumed program takes crew
//! down, the file it leaves says so, and the next `/restore` opens that
//! pane as a plain shell instead of running the program again. The file
//! is deleted only once the panes have spawned.
use std::path::{Path, PathBuf};

use crate::sessionsave::{load_at, SavedPane, Session};

/// The panes `/restore` should open from `p`, as they were saved; the file
/// itself is rewritten with each resume marked tried first. When the mark
/// cannot be written, no resume runs: every pane comes back a shell.
pub(crate) fn take_at(p: Option<PathBuf>) -> Vec<SavedPane> {
    let mut panes = load_at(p.clone());
    if panes.iter().all(|sp| sp.resume.is_none()) {
        return panes;
    }
    if !p.as_deref().is_some_and(mark) {
        for sp in &mut panes {
            if let Some(r) = &mut sp.resume {
                r.tried = true;
            }
        }
    }
    panes
}

/// Rewrite `p` with every resume marked tried. Whether it was written.
fn mark(p: &Path) -> bool {
    let Some(mut s) = read(p) else { return false };
    for r in s.panes.iter_mut().filter_map(|sp| sp.resume.as_mut()) {
        r.tried = true;
    }
    toml::to_string(&s)
        .ok()
        .is_some_and(|text| crate::sessionfile::write_private(p, &text).is_ok())
}

fn read(p: &Path) -> Option<Session> {
    toml::from_str(&std::fs::read_to_string(p).ok()?).ok()
}

/// Whether `p` is a session a `/restore` already started on: it holds a
/// resume marked tried. Launch rotation does not keep such a file over a
/// newer run's live one just because the mark made it the newer file.
pub(crate) fn spent(p: &Path) -> bool {
    read(p).is_some_and(|s| {
        s.panes
            .iter()
            .any(|sp| sp.resume.as_ref().is_some_and(|r| r.tried))
    })
}

#[cfg(test)]
#[path = "sessiontried_tests.rs"]
mod tests;
