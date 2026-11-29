//! Fork, broker side: a pane opened from "fork from here" (Ctrl+B, `f`) starts
//! its broker already knowing the conversation up to the cut.
//!
//! WHY a command and not the session log: `session-live.md` has no task ids
//! to cut at, folds its oldest half away past 32 KB, and is ONE file the whole
//! project shares; `/resume` reads only its last 2 KB and only when asked. The
//! pane is the one place that knows which message a task came from, so it
//! sends the turns before the cut ([`crate::PluginCommand::Fork`]) and they go
//! through the same [`super::thread::Thread::record`] a finished turn does:
//! same caps, same clipping, same render in front of the next task.
//!
//! A forked broker also leaves the project's log alone: it appends nothing (the
//! file is read, pushed and rewritten whole, so two brokers would drop each
//! other's lines and mix the fork into the original's `/resume`). `rotate` renames the
//! live log the ORIGINAL pane is still appending to, and the "N messages from
//! your last session" offer would advertise that pane's conversation inside
//! the fork. The app marks the fork's broker with [`ENV`].
use std::path::Path;

use super::thread::{self, SharedThread};

/// Set by the app on a forked pane's broker. Read once, at start.
pub(super) const ENV: &str = "CREW_FORK_PANE";

pub(super) fn is_fork() -> bool {
    std::env::var_os(ENV).is_some()
}

/// Broker start: rotate the previous run's log, unless this broker is a fork.
pub(super) fn rotate() {
    rotate_at(is_fork(), &super::sessionlog::base_dir());
}

pub(super) fn rotate_at(fork: bool, base: &Path) {
    if !fork {
        super::sessionlog::rotate_at(base);
    }
}

/// The "yesterday's conversation is here" note; a fork has none to offer.
pub(super) fn resume_offer() -> Option<String> {
    resume_offer_at(is_fork(), &super::sessionlog::base_dir())
}

pub(super) fn resume_offer_at(fork: bool, base: &Path) -> Option<String> {
    (!fork).then(|| super::sessionlog::resume_offer_at(base))?
}

/// Replace what this broker remembers with `turns`, oldest first.
pub(super) fn seed(shared: &SharedThread, turns: Vec<(String, String)>) {
    let mut t = thread::lock(shared);
    t.clear();
    for (asked, answered) in turns {
        t.record(&asked, &answered);
    }
}

#[cfg(test)]
#[path = "forkseed_tests.rs"]
mod tests;
