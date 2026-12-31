use super::*;
use crate::broker::changed::summary;
use crate::broker::receipt::headline;

#[test]
fn a_receipt_keeps_its_head_and_loses_the_patch_and_the_hint() {
    let line = summary(&[('M', "src/a.rs".into())], true).unwrap();
    assert!(line.contains("undo that"), "the pane still gets it: {line}");
    let head = headline(1, Some("stopped"), &line, (2, 1));
    let card = format!("{head}\n```diff\n+undo\n```");
    assert_eq!(
        log_note(&card).unwrap(),
        "task #1 stopped \u{b7} 1 file changed (+2 \u{2212}1): ~ src/a.rs"
    );
}

#[test]
fn a_failing_checks_output_is_kept_whole() {
    let said = "check: make \u{2014} FAILED\nexpected\n```\na\n```\ngot b";
    assert_eq!(log_note(said).as_deref(), Some(said));
}

#[test]
fn what_only_a_pane_can_answer_is_left_out() {
    assert_eq!(log_note(SNAPSHOT), None);
    let pass = format!("taking one pass at it{PASS_HINT}");
    assert_eq!(log_note(&pass).as_deref(), Some("taking one pass at it"));
}
