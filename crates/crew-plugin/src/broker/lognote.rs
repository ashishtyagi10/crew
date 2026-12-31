//! Smith's end-of-task notes as a log reads them (`crew exec`).
//!
//! The notes are written for the pane: it folds the receipt's diff under its head, and it can be
//! told "undo that" or "/diff". A headless run has one task and nobody to answer, so its log keeps
//! what happened and drops the patch (`git diff` has it) and the hints. Each hint is a constant its
//! writer uses too, so a reworded one cannot slip back into the log.

/// Ends the receipt's file list, once a session and on every stop or failure (`changed::summary`).
pub(super) const UNDO_HINT: &str =
    " \u{2014} /diff shows them; \u{201c}undo that\u{201d} puts them back";
/// Ends the receipt of a repair pass that was cut short (`repairmade`). The newest checkpoint is
/// the task's own, so undoing half a repair undoes the task with it.
pub(super) const PASS_UNDO_HINT: &str =
    " \u{2014} \u{201c}undo that\u{201d} puts back the task's edits too";
/// Ends the line that announces the repair pass (`selfrepair`).
pub(super) const PASS_HINT: &str =
    " \u{2014} say \u{201c}don't fix it yourself\u{201d} to stop this";
/// The first snapshot of a session, a hint from end to end (`stdio::auto_checkpoint`).
pub(super) const SNAPSHOT: &str =
    "snapshot taken before this task \u{2014} say \u{201c}undo that\u{201d} to put it back";

/// What a log keeps of `note`; `None` when nothing in it is for a log.
pub fn log_note(note: &str) -> Option<String> {
    if note == SNAPSHOT {
        return None;
    }
    // Only a receipt carries the patch; a failing check's output may hold a fence of its own.
    let kept = match note.starts_with("task #") {
        true => note.split("\n```").next().unwrap_or(note),
        false => note,
    };
    let hints = [UNDO_HINT, PASS_UNDO_HINT, PASS_HINT];
    Some(hints.iter().fold(kept.to_string(), |s, h| s.replace(h, "")))
}

#[cfg(test)]
#[path = "lognote_tests.rs"]
mod tests;
