//! A drag after a double or triple click, on a real terminal pane, through
//! the same calls the mouse events make and in their order.
use crate::app::CrewApp;
use crate::pointer::prog::app_tests::{app_with, drawn_cell, feed, term_pane};

/// Row 1: `alpha` 2–6, `beta` 8–11, `gamma` 13–17, `delta` 19–23.
const TEXT: &[u8] = b"\x1b[2J\x1b[H\r\n  alpha beta gamma delta\r\n  second line here";

fn at(app: &mut CrewApp, cell: (u16, u16)) {
    let marker = if cell.0 == 1 { "alpha" } else { "second" };
    app.cursor = drawn_cell(app, marker, cell);
    app.cursor_in = true;
}

/// A left press, as `events.rs` makes it.
fn press(app: &mut CrewApp, cell: (u16, u16)) {
    at(app, cell);
    if let Some(i) = app.selection_press() {
        app.click_gesture(i, false);
        app.card_press(i);
    }
}

fn release(app: &mut CrewApp) {
    app.selection_release();
    app.card_drop();
}

fn move_to(app: &mut CrewApp, cell: (u16, u16)) {
    at(app, cell);
    app.selection_drag();
    app.card_drag_move();
}

/// `clicks` presses at `cell` (releasing between them), held after the last.
fn run(app: &mut CrewApp, clicks: u8, cell: (u16, u16)) {
    for n in 1..=clicks {
        press(app, cell);
        if n < clicks {
            release(app);
        }
    }
}

fn setup(panes: usize) -> CrewApp {
    let mut app = app_with((0..panes).map(|_| term_pane(None)).collect(), false, 0);
    feed(&mut app, 0, TEXT);
    app
}

#[test]
fn a_drag_after_a_double_click_widens_by_whole_words() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = setup(1);
    run(&mut app, 2, (1, 9));
    assert_eq!(app.pane_selection_text(0).as_deref(), Some("beta"));
    assert_eq!(crate::sysclip::text().as_deref(), Some("beta"), "copied");
    move_to(&mut app, (1, 15));
    release(&mut app);
    assert_eq!(app.pane_selection_text(0).as_deref(), Some("beta gamma"));
    assert_eq!(crate::sysclip::text().as_deref(), Some("beta gamma"));
}

#[test]
fn backwards_the_far_end_snaps_to_the_start_of_its_word() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = setup(1);
    run(&mut app, 2, (1, 15));
    move_to(&mut app, (1, 4));
    release(&mut app);
    assert_eq!(
        app.pane_selection_text(0).as_deref(),
        Some("alpha beta gamma")
    );
}

#[test]
fn a_jitter_inside_the_word_keeps_just_the_word() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = setup(1);
    run(&mut app, 2, (1, 9));
    move_to(&mut app, (1, 10));
    release(&mut app);
    assert_eq!(app.pane_selection_text(0).as_deref(), Some("beta"));
}

#[test]
fn a_drag_after_a_triple_click_widens_by_whole_lines() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = setup(1);
    run(&mut app, 3, (1, 9));
    move_to(&mut app, (2, 4));
    release(&mut app);
    let text = app.pane_selection_text(0).unwrap_or_default();
    assert!(text.starts_with("  alpha beta gamma delta"), "{text:?}");
    assert!(text.trim_end().ends_with("second line here"), "{text:?}");
}

/// Before: the double click dropped the drag, `card_press` then took the
/// press for a card pick-up, and the same drag swapped the two panes.
#[test]
fn a_drag_after_a_double_click_never_carries_the_card() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = setup(2);
    feed(&mut app, 1, b"\x1b[2J\x1b[H\r\n  other pane");
    let first = app.panes[0].uid;
    run(&mut app, 2, (1, 9));
    assert!(app.card_drag.is_none(), "no card in hand");
    app.cursor = drawn_cell(&mut app, "other", (1, 4));
    app.selection_drag();
    app.card_drag_move();
    release(&mut app);
    assert_eq!(app.panes[0].uid, first, "the panes did not swap");
    // The words up to the pane's edge, where the drag left it (`dragscroll`).
    assert_eq!(
        app.pane_selection_text(0).as_deref(),
        Some("beta gamma delta")
    );
    assert!(app.pane_selection_text(1).is_none(), "none of the other's");
}
