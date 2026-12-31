//! A reply the token ceiling cut before a word ends the turn as a failed call does.
use super::kit::{run_whole, CUT};
use crate::tools::budget::ToolBudget;

/// At once, after a tool, and as the last word of a spent budget, on both engines: the task fails
/// with the reason as its output, asks nobody again, and what the cut reply cost is counted.
#[tokio::test]
async fn a_reply_cut_before_a_word_is_a_failure_that_was_billed() {
    let bare = "cut off at the token limit before a word";
    let spent = format!("tool budget spent (4 rounds), then {bare}");
    for native in [true, false] {
        for (asks, why, calls) in [(0, bare, 1), (1, bare, 2), (3, spent.as_str(), 4)] {
            let got = run_whole(native, asks, Some(CUT), ToolBudget::solo()).await;
            let on = format!("native {native}, {asks} asks");
            assert_eq!(got.attempt.result.output, why, "{on}");
            assert!(!got.attempt.result.success, "{on}");
            assert!(!got.attempt.transient, "cut again at the same place: {on}");
            assert_eq!(got.failed, [why], "{on}");
            assert_eq!((got.seen.len(), got.billed), (calls, calls), "{on}");
        }
    }
}
