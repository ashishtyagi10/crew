//! A document window's mouse, without the window: what it hands the document.
use super::*;
use crate::viewpane::mousesel::tests::{cell, doc};

const COLS: u16 = 60;

fn selected(p: &ViewPane) -> Option<String> {
    p.selected_text()
}

#[test]
fn only_a_held_button_selects() {
    let (mut p, mut m) = (doc("one two three\n"), Mouse::default());
    assert!(!m.moved(&mut p, (0, 6), COLS), "nothing is held");
    // The text is drawn from the second column on.
    m.press(&mut p, (0, 1), false, COLS);
    assert!(!m.moved(&mut p, (0, 1), COLS), "still on the cell pressed");
    assert!(m.moved(&mut p, (0, 4), COLS));
    assert_eq!(selected(&p).as_deref(), Some("one"));
    m.release(&mut p, COLS, 20);
    assert!(!p.mouse_held);
    assert!(!m.moved(&mut p, (0, 9), COLS));
    assert_eq!(selected(&p).as_deref(), Some("one"));
    m.press(&mut p, (0, 8), true, COLS);
    assert_eq!(selected(&p).as_deref(), Some("one two"), "Shift extends");
}

/// Called straight after one another, the presses are inside the real 400 ms.
#[test]
fn a_run_of_clicks_takes_the_word_then_the_line() {
    let (mut p, mut m) = (doc("one two three\n"), Mouse::default());
    for want in [None, Some("two"), Some("one two three"), None] {
        m.press(&mut p, (0, 5), false, COLS);
        m.release(&mut p, COLS, 20);
        assert_eq!(selected(&p).as_deref(), want);
    }
}

#[test]
fn a_drag_off_the_page_ends_on_its_nearest_cell() {
    let grid = crew_term::GridSize { cols: 10, rows: 5 };
    let at = |x, y| near((x, y), (20.0, 30.0), (8.0, 16.0), grid);
    assert_eq!(at(0.0, 0.0), (0, 0));
    assert_eq!(at(20.0 + 8.0 * 3.5, 30.0 + 16.0 * 2.5), (2, 3));
    assert_eq!(at(900.0, 900.0), (4, 9));
}

/// The first click of the run showed the `**` and pushed the text along: a
/// slip of a cell under the second keeps the word, and coming back does too.
#[test]
fn a_hand_that_slips_on_a_double_click_keeps_the_word() {
    let (mut p, mut m) = (doc("intro\n\nplain **bold** tail\n"), Mouse::default());
    let at = cell(&p, "tail");
    m.press(&mut p, at, false, COLS);
    m.release(&mut p, COLS, 20);
    m.press(&mut p, at, false, COLS);
    for (to, want) in [(1, "tail"), (0, "tail"), (5, "tail"), (1, "tail")] {
        m.moved(&mut p, (at.0, at.1 + to), COLS);
        assert_eq!(selected(&p).as_deref(), Some(want));
    }
    m.moved(&mut p, (at.0, at.1 - 8), COLS);
    assert_ne!(
        selected(&p).as_deref(),
        Some("tail"),
        "a real drag still grows"
    );
}
