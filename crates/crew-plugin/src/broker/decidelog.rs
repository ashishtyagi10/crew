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
pub(crate) fn save_live(base: &Path, items: &[String]) {
    let path = live(base);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, items.join("\n"));
}

/// What a running broker in this project holds now (a fork starts from it).
pub(crate) fn load_live(base: &Path) -> Vec<String> {
    read(&live(base))
}

/// Broker start, when the session log rotated (`moved`): the previous run's
/// note becomes the resumable one, or goes if that run filed none. Always in
/// step with `last-session.md`, so a resume never pairs one run's conversation
/// with an older run's decisions.
pub(crate) fn rotate(base: &Path, moved: bool) {
    match (moved, live(base).exists()) {
        (false, _) => {}
        (true, true) => drop(std::fs::rename(live(base), last(base))),
        (true, false) => drop(std::fs::remove_file(last(base))),
    }
}

/// `/resume`: the previous run's decisions into `d`.
pub(crate) fn restore_last(d: &Decisions, base: &Path) {
    d.restore(read(&last(base)));
}

#[cfg(test)]
#[path = "decidelog_tests.rs"]
mod tests;
