//! A worker the budget stopped, run whole: its last word, and the turn that got none.
use super::kit::{run, run_whole, CALL, HINT, NOTE, STOP};
use super::INSTRUCTION;
use crate::provider::CompletionRequest;
use crate::tools::budget::ToolBudget;

/// Two rounds run, the third ask's batch runs past the budget, and one more
/// call with the tools taken away turns all three into the answer.
#[tokio::test]
async fn a_worker_the_budget_stops_answers_from_what_it_gathered() {
    for native in [true, false] {
        let (out, seen, billed) = run(native, u32::MAX, Some("the answer is 42")).await;
        // Two rounds, the ask past the budget, then the last word.
        assert_eq!(seen.len(), 4, "native {native}");
        let offered = |r: &CompletionRequest| !r.tools.is_empty() || r.prompt.contains(HINT);
        assert!(seen[..3].iter().all(offered), "native {native}");
        // No tools on the last word, on the wire or in the prompt.
        let last = &seen[3];
        let bare = last.tools.is_empty() && !last.prompt.contains(HINT);
        assert!(bare, "native {native}: {}", last.prompt);
        // Tool turns with no tools beside them are a request Anthropic refuses.
        assert!(last.turns.is_empty(), "native {native}");
        let carried = ["weather?", INSTRUCTION];
        assert!(
            carried.iter().all(|s| last.prompt.contains(s)),
            "{}",
            last.prompt
        );
        assert_eq!(
            last.prompt.matches("RESULT:\nOslo 4C").count(),
            3,
            "native {native}: the batch past the budget ran, and is read: {}",
            last.prompt
        );
        assert!(!last.prompt.contains("not run"), "{}", last.prompt);
        assert_eq!(
            out,
            format!("the answer is 42\n\n{NOTE}"),
            "native {native}"
        );
        assert_eq!(billed, 4, "native {native}: the last word is billed too");
    }
}

/// No last word, no answer: the task fails, with the spent budget and the reason as its output.
#[tokio::test]
async fn a_failed_last_word_fails_the_task_and_says_why() {
    let spent = "tool budget spent (4 rounds), then";
    for native in [true, false] {
        for (last, why, billed) in [
            (None, "http error: reset", 3),
            // Asked three times over (`provider::resume`), billed as the one round it is.
            (Some("  \n"), "an empty reply", 4),
            (
                Some("@tool weather:current {}"),
                "a call for one more tool, and no answer",
                4,
            ),
            (Some(CALL), "a call for one more tool, and no answer", 4),
        ] {
            let got = run_whole(native, u32::MAX, last, ToolBudget::solo()).await;
            assert_eq!(got.attempt.result.output, format!("{spent} {why}"));
            assert!(!got.attempt.result.success, "native {native}: {why}");
            assert_eq!(got.failed, [format!("{spent} {why}")], "native {native}");
            assert_eq!(got.billed, billed, "native {native}: {why}");
            // The pool is empty: a second run could not use a tool.
            assert!(!got.attempt.transient, "native {native}: {why}");
        }
    }
}

/// An agent at its own ceiling with rounds left in the run's pool: a failure that passes may
/// earn the task its second run, one that lasts may not.
#[tokio::test]
async fn a_failed_last_word_passes_only_while_the_pool_has_rounds() {
    for (last, passes) in [(None, true), (Some(" "), false)] {
        let got = run_whole(true, u32::MAX, last, ToolBudget::for_run(3)).await;
        assert!(!got.attempt.result.success);
        assert_eq!(got.attempt.transient, passes, "{last:?}");
    }
}

/// A stop pressed while the last word is on its way is a stop, not a failure, and says nothing.
#[tokio::test]
async fn a_stop_during_the_last_word_is_no_failure() {
    for native in [true, false] {
        let got = run_whole(native, u32::MAX, Some(STOP), ToolBudget::solo()).await;
        assert!(got.attempt.stopped, "native {native}");
        assert_eq!(got.failed, [""; 0], "native {native}");
    }
}

/// The words above a call the last word still made are the answer; the call is cut.
#[tokio::test]
async fn a_last_word_with_a_call_under_it_answers_without_the_call() {
    let said = "it is 42\n```json\n@tool weather:current {\n  \"q\": 1\n}\n```\n@done";
    for native in [true, false] {
        let (out, _, _) = run(native, u32::MAX, Some(said)).await;
        assert_eq!(out, format!("it is 42\n\n{NOTE}"), "native {native}");
    }
}

/// A worker whose last reply answered is left alone: no extra call.
#[tokio::test]
async fn a_worker_that_answered_within_budget_makes_no_extra_call() {
    for native in [true, false] {
        let (out, seen, billed) = run(native, 1, Some("unused")).await;
        assert_eq!(out, "done early", "native {native}");
        assert_eq!((seen.len(), billed), (2, 2), "native {native}");
    }
}
