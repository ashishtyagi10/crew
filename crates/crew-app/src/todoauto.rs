//! A new `@project` todo runs itself: the pure half — the switch, and when
//! a queued row is ready.
//!
//! The user, 2026-11-28: "auto-run every project and add Fixes #N". The row
//! is queued at add time (see [`crate::todopane::autoadd`]) and waits here
//! for its GitHub issue number, because the prompt names the issue and a
//! run started before the sync files it could not. The wait is bounded: a
//! project that is no GitHub checkout, or a `gh` that fails, would otherwise
//! hold the row forever. The impure half, which owns panes, is
//! [`crate::todoautorun`].
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// How long a row waits for its issue before it runs with the title alone.
/// The sync files about 3 s after a list change; this leaves room for a
/// slow `gh` without leaving a non-GitHub project waiting long.
pub(crate) const ISSUE_WAIT_MS: u64 = 20_000;

#[derive(Serialize, Deserialize, Default)]
struct Switch {
    #[serde(default)]
    off: bool,
}

/// Beside `ghissues.toml` and `todos.toml`: its own file, so the issue sync
/// and the auto-run can be switched independently.
fn path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("crew").join("todoauto.toml"))
}

/// Whether the user turned auto-run off. Never reads the user's file under
/// test, so no machine's setting decides a test.
pub(crate) fn is_off() -> bool {
    if cfg!(test) {
        return false;
    }
    let text = path().and_then(|p| std::fs::read_to_string(p).ok());
    text.and_then(|t| toml::from_str::<Switch>(&t).ok())
        .is_some_and(|s| s.off)
}

/// Whether the issue sync is off (`/todo issues off`). Like [`is_off`], it
/// never reads the user's file under test: the tick asks every half second.
pub(crate) fn sync_off() -> bool {
    !cfg!(test) && crate::ghissues::is_off()
}

/// How one attempt to start a queued row ended.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) enum RunOutcome {
    /// An agent pane opened.
    Started,
    /// Refused for good (no directory, no agent, a done or untagged row).
    Dropped,
    /// Refused for now (smith is busy): the row goes back in the queue.
    Busy,
}

impl RunOutcome {
    /// Whether the row keeps its place in the queue.
    pub(crate) fn requeue(self) -> bool {
        self == RunOutcome::Busy
    }
}

/// Keep the switch. Writes are skipped under test, as `ghissues::set_off`.
pub(crate) fn set_off(off: bool) {
    let Some(p) = path().filter(|_| !cfg!(test)) else {
        return;
    };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(s) = toml::to_string(&Switch { off }) {
        let _ = std::fs::write(p, s);
    }
}

/// What the tick knows about one queued row.
pub(crate) struct Facts {
    /// The row still exists, is not done, and still has a project.
    pub runnable: bool,
    pub has_issue: bool,
    /// `/todo issues off`: no issue will ever come.
    pub sync_off: bool,
    pub waited_ms: u64,
    /// An earlier run for the same project is still at work.
    pub project_busy: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Ready {
    Run,
    Wait,
    /// Deleted, ticked, or untagged while it waited: forget it.
    Drop,
}

/// One run per project at a time, so a busy project holds even a row whose
/// issue is already there; the wait clock keeps running meanwhile.
pub(crate) fn ready(f: &Facts) -> Ready {
    if !f.runnable {
        Ready::Drop
    } else if f.project_busy {
        Ready::Wait
    } else if f.has_issue || f.sync_off || f.waited_ms >= ISSUE_WAIT_MS {
        Ready::Run
    } else {
        Ready::Wait
    }
}

#[cfg(test)]
#[path = "todoauto_tests.rs"]
mod tests;
