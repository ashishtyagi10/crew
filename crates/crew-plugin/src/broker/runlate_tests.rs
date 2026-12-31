use super::*;

const LATE: Killed = Killed::Late(Duration::from_secs(120));
const HEAD: &str =
    "timed out after 120s; command killed \u{2014} raise it with CREW_SYS_TIMEOUT_MS";

fn printed(out: &str, err: &str, cut: bool) -> Option<Printed> {
    Some(((out.into(), cut), (err.into(), false)))
}

#[test]
fn the_message_ends_on_what_the_command_had_printed() {
    let both = said(LATE, printed("a\nb\n", "warn\n", false));
    let end = "; it had printed:\na\nb\n--- stderr ---\nwarn";
    assert_eq!(both, format!("{HEAD}{end}"));
    let out = said(LATE, printed("a\n", "", false));
    assert_eq!(out, format!("{HEAD}; it had printed:\na"));
    let err = said(LATE, printed("", "e\n", false));
    assert_eq!(err, format!("{HEAD}; it had printed:\n--- stderr ---\ne"));
    let none = said(LATE, printed("\n", "", false));
    assert_eq!(none, format!("{HEAD}; it had printed nothing"));
}

/// A pipe still held open gives no output to speak of, and that is not "nothing".
#[test]
fn an_output_that_could_not_be_read_is_not_called_empty() {
    assert_eq!(said(LATE, None), HEAD);
}

#[test]
fn a_long_output_keeps_its_end_and_a_cut_one_says_which_end() {
    let long: String = (0..2_000).map(|i| format!("line {i}\n")).collect();
    let text = said(LATE, printed(&long, &long, false));
    assert!(text.len() < 2 * KEPT + 200, "{}", text.len());
    assert_eq!(text.matches("line 1999").count(), 2, "{text}");
    assert!(!text.contains("line 0\n"), "{text}");
    let cut = said(LATE, printed("a\n", "", true));
    assert!(cut.contains("more than 64 KB, up to there:\na"), "{cut}");
}

/// Its limit is not what ended it, so nobody is told to raise one.
#[test]
fn a_stopped_command_says_who_ended_it_and_names_no_limit() {
    let why = said(Killed::Stopped, printed("a\n", "", false));
    assert_eq!(
        why,
        "its task was stopped; command killed; it had printed:\na"
    );
    assert!(was_stopped(&why) && !is_late(&why));
    assert!(
        was_stopped(&format!("ERROR: {why}")),
        "as a text turn has it"
    );
    assert!(!was_stopped(&said(LATE, None)));
    assert!(!was_stopped("exit 1\nits task was stopped"));
}

#[test]
fn only_a_killed_command_is_late() {
    assert!(is_late(&said(LATE, None)));
    assert!(!is_late("spawn /bin/sh: no such file"));
}

#[test]
fn the_pane_gets_the_last_three_lines_or_the_ones_that_name_a_failure() {
    let hung = said(LATE, printed("a\nb\nc\nd\n", "e\n", false));
    let shown = brief(&hung);
    assert_eq!(shown, format!("{HEAD}; it had printed:\nc\nd\ne"));
    let red = "test x ... FAILED\ntest 1 ... ok\ntest 2 ... ok\ntest 3 ... ok\n";
    let shown = brief(&said(LATE, printed(red, "", false)));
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
    let shown = brief(&said(LATE, printed(out, err, false)));
    let end = "had printed:\ntest b ... ok\ntest c has been running for over 60 seconds\n  --> src/a.rs:1:1";
    assert!(shown.ends_with(end), "{shown}");
    // One stream alone has all the room.
    let shown = brief(&said(LATE, printed("", "a\nb\nc\nd\n", false)));
    assert!(shown.ends_with("had printed:\nb\nc\nd"), "{shown}");
}

#[test]
fn the_thread_keeps_the_very_end_of_both_streams() {
    let long: String = (0..2_000).map(|i| format!("line {i}\n")).collect();
    let text = said(LATE, printed(&long, &long, true));
    let cap = super::super::thread::ANSWER_CAP;
    assert!(text.len() <= cap, "{} over {cap}", text.len());
}
