//! What the repair pass itself changed, on a receipt of its own.
//!
//! The task's receipt goes out before its check runs, so what the pass then edited, unasked, was
//! named nowhere: not in the pane, not by `crew exec`. It is measured from the tree the pass
//! found, not from the task's checkpoint, which would tell the task's own edits a second time.
use std::path::Path;

use crate::PluginEvent;

use super::changed;
use super::relay::msg;
use super::selfcheck::Outcome;

/// How the pass ended, as its receipt's head says it. Neither of the last two is the head of a
/// failed TASK (`receipt::said`): the task was over, and had its answer, before the pass began.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Ended {
    Done,
    Failed,
    Stopped,
}

impl Ended {
    fn words(self) -> &'static str {
        match self {
            Ended::Done => "repair pass",
            Ended::Failed => "repair pass failed",
            Ended::Stopped => "repair pass stopped",
        }
    }
}

/// The tree as it stands, before the pass touches it; `None` outside git.
pub(super) fn tree(dir: Option<&Path>) -> Option<String> {
    super::checkpoint::worktree_tree(dir?).ok()
}

/// Emit the pass's receipt: head and diff in one note, as the task's own is, so the pane folds
/// the diff and files the second verdict into it. Answers whether the pass changed a file, or
/// `None` when git cannot say or the pass was cut short before it could. One cut short after an
/// edit leaves half a repair, so it says what undoing takes back.
pub(super) fn tell(
    (task, dir): (u64, Option<&Path>),
    before: Option<&str>,
    ended: Ended,
    emit: &mut dyn FnMut(PluginEvent) -> anyhow::Result<()>,
) -> anyhow::Result<Option<bool>> {
    let (Some(dir), Some(before)) = (dir, before) else {
        return Ok(None);
    };
    let Ok(changes) = changed::since(dir, before) else {
        return Ok(None);
    };
    let Some(mut files) = changed::summary(&changes, false) else {
        if ended == Ended::Done {
            return Ok(Some(false));
        }
        // It never got to an edit, which says nothing about the check: no `changed` to go by.
        let said = format!("the {} before it changed a file", ended.words());
        emit(msg("agent smith", said))?;
        return Ok(None);
    };
    if ended != Ended::Done {
        files.push_str(super::lognote::PASS_UNDO_HINT);
    }
    let patch = changed::patch(dir, before).unwrap_or_default();
    let totals = super::receipt::totals(&patch);
    let mut note = super::receipt::head(task, Some(ended.words()), &files, totals);
    if let Some(diff) = super::taskdiff::diff_note(&patch) {
        note = format!("{note}\n{diff}");
    }
    emit(msg("agent smith", note))?;
    Ok(Some(true))
}

/// The verdict of the check that ran after the pass. One that `changed` nothing says so: a check
/// that fails and then passes over the same files is the thing to look at. "git sees", because a
/// pass may have worked on ignored files alone (`npm install`).
pub(super) fn verdict(cmd: &str, after: &Outcome, changed: Option<bool>) -> String {
    let said = match after.ok {
        true => super::checkverdict::repaired(cmd),
        false => super::selfcheck::line(cmd, after),
    };
    if !after.ran {
        return said + "\n(so it is not known whether the pass fixed it)";
    }
    let more = match (after.ok, changed) {
        (true, Some(false)) => {
            "\nthe pass changed no file git sees, so the check itself may be flaky"
        }
        (true, _) => "",
        (false, Some(false)) => "\n(one pass was not enough: it changed no file git sees)",
        (false, _) => "\n(one pass was not enough)",
    };
    said + more
}

// The check is a shell command, which `sys:run` has on unix alone.
#[cfg(all(test, unix))]
#[path = "repairmade_tests.rs"]
mod tests;
