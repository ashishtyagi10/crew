//! A drag after a double or triple click on a Far pane (a pane selected
//! through `gridsel`, not a terminal), through the calls the mouse events
//! make, in their order, at cells found in the built frame.
use crate::app::CrewApp;
use crate::pane::{Pane, PaneContent};
use crate::pointer::prog::app_tests::{app_with, drawn_cell, term_pane};

/// Content row 2 reads `alpha beta gamma.txt` from col 4: `alpha` 4–8,
/// `beta` 10–13, `gamma.txt` 15–23. Row 3 is `second.txt`.
fn setup(panes: usize) -> CrewApp {
    let dir = std::env::temp_dir().join("crew-gridwiden-app");
    let _ = std::fs::create_dir_all(&dir);
    std::fs::write(dir.join("alpha beta gamma.txt"), "").unwrap();
    std::fs::write(dir.join("second.txt"), "").unwrap();
    let far = |dir: &std::path::Path| -> Pane {
        let mut p = term_pane(None);
        p.content = PaneContent::Far(crate::farpane::FarPane::new(dir.to_path_buf()));
        p
    };
    app_with((0..panes).map(|_| far(&dir)).collect(), false, 0)
}

fn at(app: &mut CrewApp, cell: (u16, u16)) {
    let marker = if cell.0 == 2 { "alpha" } else { "second" };
    app.cursor = drawn_cell(app, marker, cell);
    app.cursor_in = true;
}

/// `clicks` presses at `cell` (released between them), held after the last.
fn run(app: &mut CrewApp, clicks: u8, cell: (u16, u16)) {
    for n in 1..=clicks {
        at(app, cell);
        if let Some(i) = app.selection_press() {
            app.click_gesture(i, false);
            app.card_press(i);
        }
        if n < clicks {
            release(app);
        }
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
fn a_drag_after_a_double_click_widens_by_whole_words() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = setup(1);
    run(&mut app, 2, (2, 11));
    assert_eq!(app.pane_selection_text(0).as_deref(), Some("beta"));
    move_to(&mut app, (2, 16));
    release(&mut app);
    assert_eq!(
        app.pane_selection_text(0).as_deref(),
        Some("beta gamma.txt")
    );
    assert_eq!(
        washed(&mut app),
        "betagamma.txt",
        "what is lit is what is copied"
    );
}

#[test]
fn backwards_the_far_end_snaps_to_the_start_of_its_word() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = setup(1);
    run(&mut app, 2, (2, 11));
    move_to(&mut app, (2, 6));
    release(&mut app);
    assert_eq!(app.pane_selection_text(0).as_deref(), Some("alpha beta"));
}

#[test]
fn a_drag_after_a_triple_click_widens_by_whole_lines() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = setup(1);
    run(&mut app, 3, (2, 11));
    let line = app.pane_selection_text(0).expect("the line");
    move_to(&mut app, (3, 5));
    release(&mut app);
    let two = app.pane_selection_text(0).expect("two lines");
    assert!(two.starts_with(&line), "{two:?} keeps {line:?}");
    assert!(
        two.lines().nth(1).is_some_and(|l| l.contains("second.txt")),
        "{two:?}"
    );
}

#[test]
fn a_drag_after_a_double_click_never_carries_the_card() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = setup(2);
    let first = app.panes[0].uid;
    run(&mut app, 2, (2, 11));
    move_to(&mut app, (2, 16));
    assert!(app.card_drag.is_none(), "no card in hand");
    release(&mut app);
    assert_eq!(app.panes[0].uid, first, "the panes did not swap");
}

/// A wheel notch mid-drag moves the content under the press cell; the drag
/// ends rather than widen from whatever word scrolled under it.
#[test]
fn a_scroll_mid_drag_ends_the_widened_drag() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = setup(1);
    run(&mut app, 2, (2, 11));
    at(&mut app, (2, 11));
    app.scroll_at_cursor(1, true);
    assert!(app.drag.is_none(), "the drag ended");
    assert!(app.cell_sel.is_none(), "stale coordinates dropped");
}
