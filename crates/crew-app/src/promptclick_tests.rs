use super::*;
use winit::keyboard::ModifiersState as M;

#[test]
fn presses_are_sent_as_the_keyboard_sends_them() {
    assert_eq!(arrows(-2, false), b"\x1b[D\x1b[D");
    assert_eq!(arrows(3, false), b"\x1b[C".repeat(3));
    assert_eq!(arrows(1, true), b"\x1bOC", "application cursor keys");
    assert_eq!(arrows(-1, true), b"\x1bOD");
    assert!(arrows(0, false).is_empty());
    assert_eq!(arrows(i64::MIN, false).len(), 3 * MAX as usize, "capped");
}

#[test]
fn only_option_alone_moves_the_cursor_and_only_on_a_mac() {
    assert_eq!(wants(M::ALT), cfg!(target_os = "macos"));
    assert!(!wants(M::ALT | M::SHIFT));
    assert!(!wants(M::ALT | M::SUPER));
    assert!(!wants(M::ALT | M::CONTROL));
    assert!(!wants(M::empty()));
}
