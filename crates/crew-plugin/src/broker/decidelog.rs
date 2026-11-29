//! The decisions note on disk, beside the session log (`sessionlog`): the same
//! live / last pair, so `/resume` reads what the previous broker run held.
//! One decision per line (they are single lines by construction, `decide::clean`).
use std::path::{Path, PathBuf};

use super::Decisions;

fn live(base: &Path) -> PathBuf {
    base.join(".crew").join("decisions-live.md")
}

fn last(base: &Path) -> PathBuf {
    base.join(".crew").join("decisions-last.md")
}

fn read(path: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    text.lines().map(str::to_string).collect()
}

/// Best-effort, like the session log: losing the file must never fail a call.
/// Written to a temp file beside it and renamed over it, so a fork reading
/// the live note never sees a half-written one.
pub(crate) fn save_live(base: &Path, items: &[String]) {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let path = live(base);
    let Some(dir) = path.parent() else { return };
    let _ = std::fs::create_dir_all(dir);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = dir.join(format!("decisions-live.{}.{n}.tmp", std::process::id()));
    match std::fs::write(&tmp, items.join("\n")) {
        Ok(()) if std::fs::rename(&tmp, &path).is_ok() => {}
        _ => drop(std::fs::remove_file(&tmp)),
    }
}

/// What a running broker in this project holds now (a fork starts from it).
pub(crate) fn load_live(base: &Path) -> Vec<String> {
    read(&live(base))
}

/// Broker start; `moved` is whether the session log rotated. A live note
/// always becomes the resumable one: it holds what the pane pinned and the
/// next `save_live` would overwrite it, so it is never left to be lost, even
/// when that run filed no session log. The one thing that costs is pairing: in
/// that case `decisions-last.md` is newer than `last-session.md`. A run whose
/// conversation rotated but which filed no note drops the old note, so a
/// resume never pairs one run's conversation with an older run's decisions.
/// Neither file moved and no note: both stay as they were.
pub(crate) fn rotate(base: &Path, moved: bool) {
    match (live(base).exists(), moved) {
        (true, _) => drop(std::fs::rename(live(base), last(base))),
        (false, true) => drop(std::fs::remove_file(last(base))),
        (false, false) => {}
    }
}

/// `/resume`: the previous run's decisions into `d`.
pub(crate) fn restore_last(d: &Decisions, base: &Path) {
    d.restore(read(&last(base)));
}

#[cfg(test)]
#[path = "decidelog_tests.rs"]
mod tests;
