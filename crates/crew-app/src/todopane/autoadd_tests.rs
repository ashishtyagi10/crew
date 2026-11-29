use super::{decide, Add};

#[test]
fn a_new_row_with_a_project_queues() {
    assert_eq!(decide(true, true, false, false), Add::Queue);
}

#[test]
fn an_edit_never_queues() {
    assert_eq!(decide(false, true, false, false), Add::Nothing);
}

#[test]
fn no_project_no_queue() {
    assert_eq!(decide(true, false, false, false), Add::Nothing);
}

#[test]
fn the_switch_off_stops_the_queue_but_not_the_ampersand() {
    assert_eq!(decide(true, true, false, true), Add::Nothing);
    assert_eq!(decide(true, true, true, true), Add::Queue);
}

#[test]
fn an_ampersand_on_an_edit_or_a_bare_row_runs_now() {
    assert_eq!(decide(false, true, true, false), Add::Run);
    assert_eq!(decide(true, false, true, false), Add::Run);
}
