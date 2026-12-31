//! Option+drag on a real terminal pane, by the calls the mouse events make.
use super::*;

/// Columns 2–6 of both rows, whichever corner the drag began on. From the top
/// right and the bottom left it copied `lph` and `eco`.
#[test]
fn an_option_drag_copies_the_same_block_from_any_corner() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let ((left, right), (top, bottom)) = ((2, 6), (1, 2));
    for (from, to) in [
        ((top, left), (bottom, right)),
        ((bottom, right), (top, left)),
        ((top, right), (bottom, left)),
        ((bottom, left), (top, right)),
    ] {
        let mut app = setup();
        drag(&mut app, from, to, ModifiersState::ALT);
        assert_eq!(copied(), "alpha\nsecon", "{from:?} to {to:?}");
        assert_eq!(washed(&mut app), "alphasecon", "{from:?} to {to:?}");
    }
}

/// Where a program has the mouse, Option+drag is the program's and Shift
/// gives it back to crew, block and all.
#[test]
fn under_a_mouse_program_shift_option_drag_takes_the_block() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = setup();
    feed(&mut app, 0, b"\x1b[?1000h\x1b[?1006h");
    drag(&mut app, (1, 6), (2, 2), ModifiersState::ALT);
    assert_eq!(copied(), "untouched");
    let mods = ModifiersState::ALT | ModifiersState::SHIFT;
    drag(&mut app, (1, 6), (2, 2), mods);
    assert_eq!(copied(), "alpha\nsecon");
}
