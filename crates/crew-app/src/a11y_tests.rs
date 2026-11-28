use super::{due, EVERY_MS};

#[test]
fn the_first_send_is_at_once_then_a_few_a_second() {
    assert!(due(false, 1_000, 1_000), "nothing sent yet: send now");
    assert!(!due(true, 1_000, 1_000 + EVERY_MS - 1), "too soon");
    assert!(due(true, 1_000, 1_000 + EVERY_MS), "due");
    assert!(!due(true, 5_000, 4_000), "a clock that stepped back waits");
}
