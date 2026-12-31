use super::super::selfcheck::{line, named, outcome};
use super::*;

#[test]
fn every_verdict_the_check_says_is_read_back() {
    let cmd = named("cargo test", Some("AGENTS.md"));
    let passed = outcome(Ok("exit 0\n".into()));
    let failed = outcome(Ok("exit 101\nerror: no\n".into()));
    let hung = outcome(Err("timed out after 120s; command killed".into()));
    assert_eq!(check_verdict(&line(&cmd, &passed)), Some(true));
    assert_eq!(check_verdict(&repaired(&cmd)), Some(true));
    assert_eq!(check_verdict(&line(&cmd, &failed)), Some(false));
    let said = line(&cmd, &hung);
    assert_eq!(check_verdict(&said), None, "{said}");
    assert!(
        said.contains("did not finish\ntimed out after 120s"),
        "{said}"
    );
}

#[test]
fn a_command_or_an_output_that_holds_the_words_decides_nothing() {
    let failed = outcome(Ok("exit 1\ncheck: x \u{2014} passed\n".into()));
    let passed = outcome(Ok("exit 0\n".into()));
    assert_eq!(
        check_verdict(&line("grep ' \u{2014} passed' log", &failed)),
        Some(false)
    );
    assert_eq!(
        check_verdict(&line("grep ' \u{2014} FAILED' log", &passed)),
        Some(true)
    );
    let hung = outcome(Err("timed out".into()));
    assert_eq!(
        check_verdict(&line("grep ' \u{2014} passed' log", &hung)),
        None
    );
    assert_eq!(check_verdict("the build \u{2014} FAILED"), None);
    assert_eq!(check_verdict("task #1: 1 file changed: + a.rs"), None);
}

/// A failure among what it had printed does not push out why there is no verdict.
#[test]
fn a_killed_check_says_so_above_the_failure_it_had_printed() {
    let why = "timed out after 120s; it had printed:\ntest a ... FAILED\ntest b ... ok";
    let said = line("make", &outcome(Err(why.into())));
    let want = "timed out after 120s; it had printed:\ntest a ... FAILED";
    assert_eq!(said, format!("check: make \u{2014} did not finish\n{want}"));
}

/// Whoever stopped it knows why: one line, and no verdict for `crew exec` to turn into a code.
#[test]
fn a_stopped_check_is_one_line_and_no_verdict() {
    let why = "its task was stopped; command killed; it had printed:\ntest a ... FAILED";
    let said = line("make", &outcome(Err(why.into())));
    assert_eq!(said, "check: make \u{2014} stopped");
    assert_eq!(check_verdict(&said), None);
    // A check that ran and printed the words is a check that failed.
    let ran = outcome(Ok(format!("exit 1\n{why}")));
    assert!(!stopped(&ran) && line("make", &ran).contains("FAILED"));
    let ran = Outcome {
        ran: true,
        ok: false,
        text: why.into(),
    };
    assert!(!stopped(&ran), "it has a verdict");
}
