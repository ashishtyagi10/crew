//! `cut_short` against the two writers of the line it reads.
use super::{cut_short, failed_answer, stopped_answer};

/// The writers and the reader of a cut turn's last line hold together, with and without
/// words above it and with the checklist's note below it.
#[test]
fn a_cut_answer_is_known_by_its_last_line() {
    let list = "checklist: 1 of 3 done \u{2014} not done: add a test";
    for before in ["", "Now let me run the tests:"] {
        for cut in [
            failed_answer(before, "an empty reply"),
            failed_answer(before, "api error: Rate limit\n\n{\"code\": 429}"),
            stopped_answer(before, 1),
            stopped_answer(before, 12),
        ] {
            assert!(cut_short(&cut), "{cut}");
            assert!(cut_short(&format!("{cut}\n\n{list}")), "{cut}");
            let quoted = format!("The log ends:\n{cut}\nThat is the rate limit.");
            assert!(!cut_short(&quoted), "{quoted}");
        }
    }
    for whole in [
        "",
        "Fixed; both tests pass.",
        "stopped \u{2014} the server is down",
        "stopped \u{2014} 3 workers",
        &format!("Fixed.\n\n{list}"),
    ] {
        assert!(!cut_short(whole), "{whole}");
    }
}
