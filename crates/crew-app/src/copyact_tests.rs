use super::*;
use crate::copymotion::Motion;
use winit::keyboard::SmolStr;

fn ch(s: &str) -> Key {
    Key::Character(SmolStr::new(s))
}

#[test]
fn every_vi_key_is_its_motion() {
    use Motion::*;
    for (k, m) in [
        ("h", Left),
        ("j", Down),
        ("k", Up),
        ("l", Right),
        ("w", WordNext),
        ("b", WordBack),
        ("e", WordEnd),
        ("0", LineStart),
        ("^", LineFirstInk),
        ("$", LineEnd),
        ("g", Top),
        ("G", Bottom),
        ("H", ScreenTop),
        ("M", ScreenMid),
        ("L", ScreenBottom),
    ] {
        assert_eq!(act(&ch(k), false), Act::Move(m), "{k}");
    }
    assert_eq!(
        act(&Key::Named(NamedKey::ArrowDown), false),
        Act::Move(Down)
    );
    assert_eq!(
        act(&Key::Named(NamedKey::ArrowLeft), false),
        Act::Move(Left)
    );
}

#[test]
fn ctrl_u_and_d_are_half_pages_and_ctrl_v_is_a_block() {
    assert_eq!(act(&ch("u"), true), Act::Move(Motion::HalfUp));
    assert_eq!(act(&ch("d"), true), Act::Move(Motion::HalfDown));
    assert_eq!(act(&ch("v"), true), Act::Select(CopySel::Block));
    // A platform that sends the control character itself.
    assert_eq!(act(&ch("\u{15}"), true), Act::Move(Motion::HalfUp));
    assert_eq!(act(&ch("\u{16}"), true), Act::Select(CopySel::Block));
    assert_eq!(act(&ch("h"), true), Act::Other, "Ctrl+h is not h");
}

#[test]
fn selection_yank_and_exit_keys() {
    assert_eq!(act(&ch("v"), false), Act::Select(CopySel::Char));
    assert_eq!(act(&ch("V"), false), Act::Select(CopySel::Line));
    assert_eq!(act(&ch("y"), false), Act::Yank);
    assert_eq!(act(&ch("q"), false), Act::Exit);
    assert_eq!(act(&Key::Named(NamedKey::Escape), false), Act::Exit);
}

#[test]
fn anything_else_is_eaten() {
    for k in ["x", "d", "i", "a", "Z", " ", "ab"] {
        assert_eq!(act(&ch(k), false), Act::Other, "{k:?}");
    }
    assert_eq!(act(&Key::Named(NamedKey::Enter), false), Act::Other);
}
