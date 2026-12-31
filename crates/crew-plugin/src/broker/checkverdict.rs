//! How a check's verdict is worded, and how it is read back.
//!
//! The pane shows the line to a person; `crew exec` turns it into an exit code. The endings are
//! constants its writers use too, so a reworded verdict cannot stop counting.
use super::selfcheck::Outcome;

const HEAD: &str = "check: ";
const PASSED: &str = " \u{2014} passed";
const PASSED_AFTER: &str = " \u{2014} passed after one pass";
const FAILED: &str = " \u{2014} FAILED";
/// No verdict: the command outlived its time limit, or could not be started.
const UNFINISHED: &str = " \u{2014} did not finish";

/// The verdict's first line for `cmd`.
pub(super) fn head(cmd: &str, o: &Outcome) -> String {
    let end = match (o.ok, o.ran) {
        (true, _) => PASSED,
        (false, true) => FAILED,
        (false, false) => UNFINISHED,
    };
    format!("{HEAD}{cmd}{end}")
}

/// The line for a check the repair pass turned green.
pub(super) fn repaired(cmd: &str) -> String {
    format!("{HEAD}{cmd}{PASSED_AFTER}")
}

/// Whether `note`, one of smith's, says the project's check passed. `None` when it is no verdict,
/// a check that did not finish included. Read off the END of its first line: the command stands
/// before it, and may hold any of these words itself.
pub fn check_verdict(note: &str) -> Option<bool> {
    let said = note.lines().next()?.strip_prefix(HEAD)?;
    if said.ends_with(FAILED) {
        return Some(false);
    }
    (said.ends_with(PASSED) || said.ends_with(PASSED_AFTER)).then_some(true)
}

#[cfg(test)]
#[path = "checkverdict_tests.rs"]
mod tests;
