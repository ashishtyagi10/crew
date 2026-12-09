use super::*;

fn tagged(aid: &str) -> RunWatch {
    let mut w = RunWatch::default();
    w.tagged(aid.into());
    w
}

#[test]
fn only_the_nonce_tagged_done_counts() {
    let mut w = tagged("9f2c");
    // A program faking a Done, and a shell integration's own Dones.
    assert!(!w.see("D;0"));
    assert!(!w.see("D;1;aid=1234"));
    assert!(!w.see("A;aid=9f2c"));
    assert_eq!(w.code, None);
    assert!(w.see("D;3;aid=9f2c"));
    assert_eq!(w.code, Some(Some(3)));
}

#[test]
fn aid_is_found_in_any_parameter_and_matched_whole() {
    let mut w = tagged("ab");
    assert!(!w.see("D;5;aid=abc"), "a longer nonce is not ours");
    assert!(w.see("D;5;k=v;aid=ab"));
    assert_eq!(w.code, Some(Some(5)));
}

#[test]
fn the_first_report_is_kept() {
    let mut w = tagged("n");
    assert!(w.see("D;7;aid=n"));
    assert!(w.see("D;0;aid=n"));
    assert_eq!(w.code, Some(Some(7)));
}

#[test]
fn a_report_without_a_code_ends_with_none() {
    let mut w = tagged("n");
    assert!(w.see("D;aid=n"));
    assert_eq!(w.code, Some(None));
}

#[test]
fn a_pane_that_is_not_a_run_sees_nothing() {
    let mut w = RunWatch::default();
    assert!(!w.see("D;0;aid="));
    assert!(!w.is_run());
}
