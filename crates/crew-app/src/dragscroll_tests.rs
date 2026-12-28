//! A drag held past its pane's edge, on real terminal panes, through the
//! calls the mouse events and the poll tick make.
use super::{pace, BEAT_MS, MAX_ROWS};
use crate::app::CrewApp;
use crate::pointer::prog::app_tests::{app_with, feed, term_pane};

fn guards() -> impl Sized {
    (
        crate::app::theme_test_guard(),
        crate::linkhover::test_guard(),
    )
}

/// Pane 0 holds 200 numbered lines, the cursor at the end of the last one.
fn setup(panes: usize) -> CrewApp {
    let mut app = app_with((0..panes).map(|_| term_pane(None)).collect(), false, 0);
    feed(&mut app, 0, b"\x1b[2J\x1b[3J\x1b[H");
    let text: Vec<String> = (0..200).map(|n| format!("line {n:04}")).collect();
    feed(&mut app, 0, text.join("\r\n").as_bytes());
    app
}

/// The pointer at `(col, row)` of pane 0, fractional and out of range alike.
fn point(app: &mut CrewApp, col: f32, row: f32) {
    let (x, y, cw, ch) = app.content_px(0).unwrap();
    app.cursor = (x + cw * (col + 0.5), y + ch * (row + 0.5));
    app.cursor_in = true;
}

fn press(app: &mut CrewApp, col: f32, row: f32) {
    point(app, col, row);
    let i = app.selection_press().expect("a pane");
    app.click_gesture(i, false);
}

fn drag_to(app: &mut CrewApp, col: f32, row: f32) {
    point(app, col, row);
    app.selection_drag();
}

fn offset(app: &CrewApp) -> usize {
    app.drag_scrollback(0).unwrap().0
}

fn rows(app: &CrewApp) -> f32 {
    f32::from(app.panes[0].grid.rows)
}

/// Ticks 16 ms apart, as the poll makes them; how many changed something.
fn hold(app: &mut CrewApp, from: u64, ticks: u64) -> usize {
    (0..ticks).filter(|t| app.drag_tick(from + t * 16)).count()
}

fn selected(app: &CrewApp) -> Vec<String> {
    let text = app.pane_selection_text(0).unwrap_or_default();
    text.lines().map(str::to_owned).collect()
}

#[test]
fn held_above_the_first_row_it_scrolls_back_and_takes_the_lines_with_it() {
    let _g = guards();
    let mut app = setup(1);
    let screen = rows(&app) as usize;
    press(&mut app, 8.0, screen as f32 - 1.0); // the end of line 0199
    drag_to(&mut app, 0.0, -1.0);
    assert_eq!(selected(&app).len(), screen, "to the top row at once");
    assert!(hold(&mut app, 1_000, 100) > 0);
    let off = offset(&app);
    assert!(off >= 20, "1.6 s at a row a beat, got {off}");
    let got = selected(&app);
    assert_eq!(got.len(), screen + off, "every line scrolled past is in it");
    assert_eq!(got.last().unwrap(), "line 0199");
    assert_eq!(got[0], format!("line {:04}", 200 - screen - off));
    app.selection_release();
    assert!(!app.drag_tick(9_000), "let go, nothing scrolls");
    assert_eq!(selected(&app), got);
}

#[test]
fn held_below_the_last_row_it_scrolls_down_and_stops_at_the_live_bottom() {
    let _g = guards();
    let mut app = setup(1);
    crate::scroll::scroll_pane(&mut app.panes[0], 30);
    let first = 200 - rows(&app) as usize - 30;
    press(&mut app, 0.0, 0.0);
    drag_to(&mut app, 20.0, 60.0);
    hold(&mut app, 1_000, 200);
    assert_eq!(offset(&app), 0);
    let got = selected(&app);
    assert_eq!(got[0], format!("line {first:04}"));
    assert_eq!(got.last().unwrap(), "line 0199");
    assert_eq!(hold(&mut app, 9_000, 50), 0, "at the end it asks no frames");
}

#[test]
fn the_top_of_the_history_ends_it_too() {
    let _g = guards();
    let mut app = setup(1);
    press(&mut app, 8.0, 3.0);
    drag_to(&mut app, 0.0, -20.0);
    hold(&mut app, 1_000, 400);
    assert_eq!(selected(&app)[0], "line 0000");
    assert_eq!(hold(&mut app, 9_000, 50), 0);
}

/// Pressed on the first row and pulled straight up, the nearest cell never
/// changes, so no move ever begins the selection: the tick has to.
#[test]
fn a_press_on_the_top_row_pulled_straight_up_still_selects() {
    let _g = guards();
    let mut app = setup(1);
    press(&mut app, 4.0, 0.0);
    drag_to(&mut app, 4.0, -1.0);
    assert!(app.pane_selection_text(0).is_none(), "still a click");
    hold(&mut app, 1_000, 20);
    let (got, off) = (selected(&app), offset(&app));
    assert!(off > 0);
    assert_eq!(got.len(), off + 1);
    let press_line = 200 - rows(&app) as usize;
    assert_eq!(got.last().unwrap(), &format!("line {press_line:04}")[..5]);
}

#[test]
fn a_pointer_level_with_the_rows_or_barely_out_scrolls_nothing() {
    let _g = guards();
    let mut app = setup(1);
    assert!(!app.drag_tick(500), "no drag");
    press(&mut app, 8.0, 5.0);
    drag_to(&mut app, -9.0, 2.0); // off the left side, level with row 2
    assert_eq!(hold(&mut app, 1_000, 50), 0);
    assert_eq!(selected(&app).len(), 4, "held to the left edge of row 2");
    let inside = 1_000 + 49 * 16;
    drag_to(&mut app, 0.0, -1.0);
    assert!(!app.drag_tick(inside + BEAT_MS - 1), "a slip is forgiven");
    assert!(app.drag_tick(inside + BEAT_MS));
}

/// The card's bottom rule arms a drag too. Holding still there is a click.
#[test]
fn a_press_under_the_last_row_held_still_is_not_a_pull() {
    let _g = guards();
    let mut app = setup(1);
    crate::scroll::scroll_pane(&mut app.panes[0], 30);
    let slack = rows(&app);
    press(&mut app, 4.0, slack);
    assert!(app.drag.is_some(), "the premise: it armed");
    app.selection_drag();
    hold(&mut app, 1_000, 50);
    assert_eq!(offset(&app), 30);
    assert!(app.pane_selection_text(0).is_none());
}

#[test]
fn the_wheel_under_a_held_drag_carries_the_end_along() {
    let _g = guards();
    let mut app = setup(1);
    press(&mut app, 8.0, 5.0);
    drag_to(&mut app, 0.0, 3.0);
    app.drag_tick(1_000);
    assert_eq!(selected(&app).len(), 3);
    crate::scroll::scroll_pane(&mut app.panes[0], 10);
    assert!(app.drag_tick(1_016));
    assert_eq!(selected(&app).len(), 13);
    assert!(!app.drag_tick(1_032), "once per scroll");
}

#[test]
fn a_double_clicks_drag_keeps_whole_words_as_it_scrolls() {
    let _g = guards();
    let mut app = setup(1);
    press(&mut app, 6.0, 2.0);
    app.selection_release();
    press(&mut app, 6.0, 2.0);
    drag_to(&mut app, 6.0, -1.0);
    hold(&mut app, 1_000, 20);
    let got = selected(&app);
    assert_eq!(got.len(), 3 + offset(&app));
    assert_eq!(got[0].len(), 4, "from a whole number: {:?}", got[0]);
    assert_eq!(got.last().unwrap().len(), "line 0000".len());
}

/// Closing any pane shifts the indexes a drag is held by.
#[test]
fn a_pane_closing_ends_the_drag() {
    let _g = guards();
    let mut app = setup(2);
    press(&mut app, 8.0, 5.0);
    drag_to(&mut app, 0.0, -1.0);
    app.close_pane(1);
    assert!(app.drag.is_none());
    assert_eq!(hold(&mut app, 1_000, 20), 0);
}

#[test]
fn further_out_is_faster_up_to_a_cap() {
    assert_eq!(pace(0.0, 20.0), 1);
    assert_eq!(pace(19.0, 20.0), 1);
    assert_eq!(pace(20.0, 20.0), 2);
    assert_eq!(pace(1e9, 20.0), MAX_ROWS);
}
