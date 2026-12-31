//! `crew exec` in a project whose own check never ends: killed at its limit, it has no verdict.
use super::execstub::{exec_with, write_call, writes};
use super::oauthstub::chat_reply;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// Long enough for a loaded machine to start the shell and print, far under the check's `sleep`.
const LIMIT_MS: &str = "3000";

/// A task that writes `hi.txt`, then `check` with [`LIMIT_MS`] to run in. A repair pass would write
/// `fixed.txt`. What `crew exec` gave, and how many model calls were told that the check failed.
fn late(tag: &str, check: &str) -> ((Option<i32>, String, String), usize) {
    let told = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&told);
    let env = [("CREW_SYS_TIMEOUT_MS", LIMIT_MS)];
    let ran = exec_with(
        &env,
        "reply",
        tag,
        check,
        &["add a greeting"],
        move |body| {
            let repair = body.contains("own check failed after");
            seen.fetch_add(usize::from(repair), Ordering::Relaxed);
            match (body.contains(r#""role":"tool""#), repair) {
                (false, false) => write_call(),
                (false, true) => writes("fixed.txt"),
                (true, false) => chat_reply("wrote hi.txt\n@done"),
                (true, true) => chat_reply("the repair pass talking"),
            }
        },
    );
    (ran, told.load(Ordering::Relaxed))
}

/// Nobody knows that it fails, so nothing is edited on the strength of it.
#[test]
fn a_check_that_ran_out_of_time_starts_no_repair_pass() {
    let ((code, out, err), told) = late("late", "echo test slow_one; sleep 60");
    assert_eq!((code, out.trim()), (Some(0), "wrote hi.txt"), "{err}");
    assert!(err.contains(" \u{2014} did not finish\ntimed out"), "{err}");
    assert!(err.contains("\ntest slow_one"), "where it was: {err}");
    assert!(!err.contains("one pass"), "{err}");
    assert_eq!(told, 0, "{err}");
}

/// The check fails, the pass edits, and the check then never ends: the failure still stands, and
/// whether the pass was enough is not claimed either way.
#[test]
fn a_check_that_ran_out_of_time_after_the_pass_is_not_called_failing() {
    let ((code, _, err), told) = late("late-second", "test -f fixed.txt && sleep 60");
    assert_eq!((code, told > 0), (Some(4), true), "{err}");
    assert!(err.contains("not known whether the pass"), "{err}");
    assert!(!err.contains("one pass was not enough"), "{err}");
}
