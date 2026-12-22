use super::*;

#[test]
fn coming_back_to_answers_says_so_once() {
    let mut a = Away::default();
    assert_eq!(a.look(true), None, "still away");
    a.answered(4);
    a.answered(4);
    a.answered(9);
    assert_eq!(a.look(true), None, "still away");
    let line = a.look(false).expect("back");
    assert!(line.contains("3 times in 2 panes"), "{line}");
    assert_eq!(a.look(false), None, "said once");
    // Away again with nothing done: nothing to say.
    assert_eq!(a.look(true), None);
    assert_eq!(a.look(false), None);
}

#[test]
fn answers_given_while_you_were_here_wait_for_a_real_return() {
    let mut a = Away::default();
    a.answered(1);
    assert_eq!(a.look(false), None, "never away: not a return");
    assert_eq!(a.look(true), None);
    assert!(a.look(false).is_some());
}
