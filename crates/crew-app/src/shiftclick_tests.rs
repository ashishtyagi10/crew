//! Shift+click on a real terminal pane, through the calls the mouse events
//! make and in their order.
use crate::app::CrewApp;
use crate::pointer::prog::app_tests::{app_with, drawn_cell, feed, term_pane};
use winit::event::MouseButton;
use winit::keyboard::{Key, ModifiersState, NamedKey};

/// Row 1: `alpha` 2–6, `beta` 8–11, `gamma` 13–17, `delta` 19–23.
const TEXT: &[u8] = b"\x1b[2J\x1b[H\r\n  alpha beta gamma delta\r\n  second line here";

fn setup() -> CrewApp {
    let mut app = app_with(vec![term_pane(None)], false, 0);
    feed(&mut app, 0, TEXT);
    crate::sysclip::put("untouched".into());
    app
}

fn at(app: &mut CrewApp, cell: (u16, u16)) {
    let marker = if cell.0 == 1 { "alpha" } else { "second" };
    app.cursor = drawn_cell(app, marker, cell);
    app.cursor_in = true;
}

/// A left press as `events.rs` makes it: the program's first, then crew's.
fn press(app: &mut CrewApp, cell: (u16, u16), mods: ModifiersState) {
    at(app, cell);
    app.mods = mods.into();
    if app.report_press(MouseButton::Left) {
        return;
    }
    if let Some(i) = app.selection_press() {
        app.click_gesture(i, false);
        app.card_press(i);
    }
}

fn release(app: &mut CrewApp) -> bool {
    app.report_release(MouseButton::Left) || app.selection_release()
}

fn click(app: &mut CrewApp, cell: (u16, u16)) -> bool {
    press(app, cell, ModifiersState::empty());
    release(app)
}

fn shift_click(app: &mut CrewApp, cell: (u16, u16)) -> bool {
    press(app, cell, ModifiersState::SHIFT);
    release(app)
}

fn drag(app: &mut CrewApp, from: (u16, u16), to: (u16, u16), mods: ModifiersState) {
    press(app, from, mods);
    at(app, to);
    app.selection_drag();
    release(app);
}

fn selected(app: &CrewApp) -> Option<String> {
    app.pane_selection_text(0)
}

fn copied() -> String {
    crate::sysclip::text().unwrap_or_default()
}

/// The glyphs the frame washes in the selection colour, in reading order.
fn washed(app: &mut CrewApp) -> String {
    let wash = crate::gridsel::wash();
    let scenes = app.build_frame();
    let mut cells: Vec<_> = scenes
        .iter()
        .flat_map(|s| s.cells.iter())
        .filter(|c| c.bg == wash && c.c != ' ')
        .map(|c| (c.row, c.col, c.c))
        .collect();
    cells.sort();
    cells.into_iter().map(|c| c.2).collect()
}

#[test]
fn a_click_then_a_shift_click_selects_what_lies_between() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = setup();
    click(&mut app, (1, 8));
    assert_eq!(washed(&mut app), "", "a click draws nothing");
    assert_eq!(selected(&app), None);
    assert_eq!(copied(), "untouched");
    assert!(shift_click(&mut app, (1, 17)), "not a plain click");
    assert_eq!(selected(&app).as_deref(), Some("beta gamma"));
    assert_eq!(copied(), "beta gamma");
    assert_eq!(washed(&mut app), "betagamma");
    // Again, the other way: the first click is still where it runs from.
    shift_click(&mut app, (1, 2));
    assert_eq!(copied(), "alpha b");
    // And on to another row.
    shift_click(&mut app, (2, 7));
    assert_eq!(copied(), "beta gamma delta\n  second");
}

#[test]
fn a_shift_click_carries_a_drag_and_keeps_a_double_clicks_words_whole() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = setup();
    drag(&mut app, (1, 8), (1, 11), ModifiersState::empty());
    assert_eq!(copied(), "beta");
    shift_click(&mut app, (1, 17));
    assert_eq!(copied(), "beta gamma");
    click(&mut app, (1, 9));
    click(&mut app, (1, 9));
    assert_eq!(copied(), "beta");
    shift_click(&mut app, (1, 15));
    assert_eq!(copied(), "beta gamma");
    shift_click(&mut app, (1, 4));
    assert_eq!(copied(), "alpha beta");
}

#[test]
fn a_plain_click_still_clears_and_a_shift_click_with_no_mark_leaves_one() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = setup();
    assert!(!shift_click(&mut app, (1, 8)), "nothing to extend");
    assert_eq!(selected(&app), None);
    // The same cell again is no selection of one letter.
    app.last_click = None;
    assert!(!shift_click(&mut app, (1, 8)));
    assert_eq!((selected(&app), copied()), (None, "untouched".into()));
    shift_click(&mut app, (1, 11));
    assert_eq!(copied(), "beta");
    assert!(!click(&mut app, (2, 3)));
    assert_eq!(selected(&app), None);
}

#[test]
fn text_the_program_wiped_takes_the_mark_with_it() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = setup();
    click(&mut app, (1, 8));
    feed(&mut app, 0, TEXT);
    assert!(!shift_click(&mut app, (1, 17)));
    assert_eq!((selected(&app), copied()), (None, "untouched".into()));
    // Gone under a held button (a key typed): the drag begins where it was pressed.
    press(&mut app, (1, 13), ModifiersState::empty());
    app.write_key(&Key::Character("a".into()), b"", |_| None);
    at(&mut app, (1, 17));
    app.selection_drag();
    release(&mut app);
    assert_eq!(copied(), "gamma");
}

/// Where a program has the mouse, Shift is the only way to select at all.
#[test]
fn under_a_mouse_program_shift_drag_starts_afresh_and_shift_click_extends() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = setup();
    feed(&mut app, 0, b"\x1b[?1000h\x1b[?1006h");
    drag(&mut app, (1, 2), (1, 6), ModifiersState::SHIFT);
    assert_eq!(copied(), "alpha");
    drag(&mut app, (1, 13), (1, 17), ModifiersState::SHIFT);
    assert_eq!(copied(), "gamma", "not carried from alpha");
    shift_click(&mut app, (1, 23));
    assert_eq!(copied(), "gamma delta");
    shift_click(&mut app, (1, 9));
    shift_click(&mut app, (1, 9));
    assert_eq!(copied(), "beta", "Shift+double-click takes a word");
}

/// Under kitty's "all keys" the press of Shift is written to the program, as
/// typing is, and typing clears the selection and snaps the view.
#[test]
fn shift_reported_to_the_program_leaves_the_mark_and_the_view() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = setup();
    click(&mut app, (1, 8));
    app.write_key(&Key::Named(NamedKey::Shift), b"", |_| None);
    shift_click(&mut app, (1, 11));
    assert_eq!(copied(), "beta");
    app.write_key(&Key::Character("a".into()), b"", |_| None);
    assert_eq!(selected(&app), None, "a letter is typing");
    feed(&mut app, 0, &b"\r\n".repeat(60));
    crate::scroll::scroll_pane(&mut app.panes[0], 5);
    let off = |app: &CrewApp| match &app.panes[0].content {
        crate::pane::PaneContent::Terminal(t) => t.pty.display_offset(),
        _ => 0,
    };
    app.write_key(&Key::Named(NamedKey::Shift), b"", |_| None);
    assert_eq!(off(&app), 5);
}

#[path = "blockdrag_tests.rs"]
mod block;
