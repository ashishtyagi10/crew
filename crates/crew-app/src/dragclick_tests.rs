//! Presses near a pane's last row that must stay clicks, whatever the tick
//! ([`super`]) would scroll.
use super::tests::{drag_to, guards, hold, offset, press, rows, setup};

/// The card's bottom rule arms a drag too. Holding still there is a click.
#[test]
fn a_press_under_the_last_row_held_still_is_not_a_pull() {
    let _g = guards();
    let mut app = setup(1);
    crate::scroll::scroll_pane(&mut app.panes[0], 30);
    let slack = rows(&app);
    press(&mut app, 4.0, slack); // arms, a row past the last
    app.selection_drag();
    hold(&mut app, 1_000, 50);
    assert_eq!(offset(&app), 30);
    assert!(app.pane_selection_text(0).is_none());
}

#[test]
fn a_click_slipping_off_with_nothing_to_scroll_stays_a_click() {
    let _g = guards();
    let mut app = setup(1);
    let last = rows(&app) - 1.0;
    press(&mut app, 4.0, last);
    drag_to(&mut app, 4.0, 60.0);
    assert_eq!(hold(&mut app, 1_000, 20), 0);
    assert!(app.pane_selection_text(0).is_none());
}

/// The first tick only starts the clock: a press that is already outside by
/// then gets the same grace as any other.
#[test]
fn the_first_tick_and_an_unfocused_window_scroll_nothing() {
    let _g = guards();
    let mut app = setup(1);
    press(&mut app, 4.0, 3.0);
    drag_to(&mut app, 4.0, -1.0);
    assert!(!app.drag_tick(1_000));
    app.win_focus = Some(false);
    assert_eq!(hold(&mut app, 1_016, 50), 0);
    assert_eq!(offset(&app), 0);
    app.win_focus = Some(true);
    assert!(app.drag_tick(9_000));
}
