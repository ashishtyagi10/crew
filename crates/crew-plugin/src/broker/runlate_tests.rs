use super::*;

const LIMIT: Duration = Duration::from_secs(120);
const HEAD: &str =
    "timed out after 120s; command killed \u{2014} raise it with CREW_SYS_TIMEOUT_MS";

fn printed(out: &str, err: &str, cut: bool) -> Option<Printed> {
    Some(((out.into(), cut), (err.into(), false)))
}

#[test]
fn the_message_ends_on_what_the_command_had_printed() {
    let both = said(LIMIT, printed("a\nb\n", "warn\n", false));
    let end = "; it had printed:\na\nb\n--- stderr ---\nwarn";
    assert_eq!(both, format!("{HEAD}{end}"));
    let out = said(LIMIT, printed("a\n", "", false));
    assert_eq!(out, format!("{HEAD}; it had printed:\na"));
    let err = said(LIMIT, printed("", "e\n", false));
    assert_eq!(err, format!("{HEAD}; it had printed:\n--- stderr ---\ne"));
    let none = said(LIMIT, printed("\n", "", false));
    assert_eq!(none, format!("{HEAD}; it had printed nothing"));
}

/// A pipe still held open gives no output to speak of, and that is not "nothing".
#[test]
fn an_output_that_could_not_be_read_is_not_called_empty() {
    assert_eq!(said(LIMIT, None), HEAD);
}

#[test]
fn a_long_output_keeps_its_end_and_a_cut_one_says_which_end() {
    let long: String = (0..2_000).map(|i| format!("line {i}\n")).collect();
    let text = said(LIMIT, printed(&long, &long, false));
    assert!(text.len() < 2 * KEPT + 200, "{}", text.len());
    assert_eq!(text.matches("line 1999").count(), 2, "{text}");
    assert!(!text.contains("line 0\n"), "{text}");
    let cut = said(LIMIT, printed("a\n", "", true));
    assert!(cut.contains("more than 64 KB, up to there:\na"), "{cut}");
}

#[test]
fn only_a_killed_command_is_late() {
    assert!(is_late(&said(LIMIT, None)));
    assert!(!is_late("spawn /bin/sh: no such file"));
}

#[test]
fn the_pane_gets_the_last_three_lines_or_the_ones_that_name_a_failure() {
    let hung = said(LIMIT, printed("a\nb\nc\nd\n", "e\n", false));
    let shown = brief(&hung);
    assert_eq!(shown, format!("{HEAD}; it had printed:\nc\nd\ne"));
    let red = "test x ... FAILED\ntest 1 ... ok\ntest 2 ... ok\ntest 3 ... ok\n";
    let shown = brief(&said(LIMIT, printed(red, "", false)));
    assert!(
        shown.ends_with("it had printed:\ntest x ... FAILED"),
        "{shown}"
    );
    assert_eq!(brief("spawn /bin/sh: no"), "spawn /bin/sh: no");
}

/// A compiler's warnings come on the other stream, after the test that hangs.
#[test]
fn a_warning_does_not_take_the_place_of_the_test_that_hangs() {
    let err = "warning: unused variable\n  --> src/a.rs:1:1\n   Running unittests src/lib.rs\n";
    let out = "test a ... ok\ntest b ... ok\ntest c has been running for over 60 seconds\n";
    let shown = brief(&said(LIMIT, printed(out, err, false)));
    let end = "had printed:\ntest b ... ok\ntest c has been running for over 60 seconds\n  --> src/a.rs:1:1";
    assert!(shown.ends_with(end), "{shown}");
    // One stream alone has all the room.
    let shown = brief(&said(LIMIT, printed("", "a\nb\nc\nd\n", false)));
    assert!(shown.ends_with("had printed:\nb\nc\nd"), "{shown}");
}

#[test]
fn the_thread_keeps_the_very_end_of_both_streams() {
    let long: String = (0..2_000).map(|i| format!("line {i}\n")).collect();
    let text = said(LIMIT, printed(&long, &long, true));
    let cap = super::super::thread::ANSWER_CAP;
    assert!(text.len() <= cap, "{} over {cap}", text.len());
}
