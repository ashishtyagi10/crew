use super::*;

#[test]
fn the_decider_sees_what_was_done_and_the_reader_also_sees_what_was_asked() {
    let mut j = Journal::default();
    j.note("to run `cargo test`", "pressed 1".into());
    j.note("", "dropped an answer".into());
    assert_eq!(j.history(), ["pressed 1", "dropped an answer"]);
    let page = listing("claude", "ship it", None, &j);
    assert!(page.contains("goal: ship it"), "{page}");
    assert!(
        page.contains("to run `cargo test` \u{2192} pressed 1"),
        "{page}"
    );
    assert!(page.contains("  dropped an answer"), "{page}");
    assert!(!page.contains("\u{2192} dropped"), "{page}");
    for _ in 0..KEEP + 5 {
        j.note("", "x".into());
    }
    assert_eq!(j.history().len(), KEEP);
}

#[test]
fn a_question_reads_as_a_few_words() {
    let cmd = Ask::Command("cargo   test\n  -p crew".into());
    assert_eq!(
        asked(Some(Moment::Question), Some(&cmd)),
        "to run `cargo test -p crew`"
    );
    assert_eq!(asked(Some(Moment::TurnEnded), None), "its turn ended");
    let long = Ask::Edit("a/".repeat(60));
    assert_eq!(
        asked(Some(Moment::Question), Some(&long)).chars().count(),
        88
    );
}
