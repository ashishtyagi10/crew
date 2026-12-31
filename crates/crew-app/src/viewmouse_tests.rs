//! Selecting in a viewer pane being edited, through the calls the mouse
//! events make and in their order, at words found in the built frame.
use crate::app::CrewApp;
use crate::pane::PaneContent;
use crate::pointer::prog::app_tests::{app_with, term_pane};
use crate::viewpane::mousesel::tests::doc;
use crate::viewpane::ViewPane;
use winit::keyboard::ModifiersState;

pub(crate) const PLAIN: ModifiersState = ModifiersState::empty();
pub(crate) const SHIFT: ModifiersState = ModifiersState::SHIFT;

pub(crate) fn guards() -> impl Sized {
    (
        crate::app::theme_test_guard(),
        crate::linkhover::test_guard(),
    )
}

pub(crate) fn setup(text: &str, editing: bool) -> CrewApp {
    let mut v = doc(text);
    let mut pane = term_pane(None);
    if !editing {
        v.stop_editing();
    }
    pane.content = PaneContent::View(v);
    let mut app = app_with(vec![pane], true, 0);
    app.build_frame();
    crate::sysclip::put("untouched".into());
    app
}

fn view(app: &mut CrewApp) -> &mut ViewPane {
    match &mut app.panes[0].content {
        PaneContent::View(v) => v,
        _ => unreachable!(),
    }
}

/// The pointer on the `nth` cell from where `word` is drawn.
pub(crate) fn point(app: &mut CrewApp, word: &str, nth: usize) {
    let cells = app.panes[0].cells(false);
    let rows = crate::copytext::rows(cells.iter().map(|c| (c.row, c.col, c.c, c.marks)));
    let hit = rows.iter().find_map(|(row, m)| {
        let line = crate::copytext::line(m, 0, 200);
        Some((*row, line[..line.find(word)?].chars().count()))
    });
    let (row, col) = hit.unwrap_or_else(|| panic!("{word:?} is not drawn"));
    at(app, (col + nth) as f32, f32::from(row));
}

fn at(app: &mut CrewApp, col: f32, row: f32) {
    let (x, y, cw, ch) = app.content_px(0).unwrap();
    app.cursor = (x + cw * (col + 0.5), y + ch * (row + 0.5));
    app.cursor_in = true;
}

/// As `events.rs` answers a left press: the editor's first, then the grid's.
pub(crate) fn press(app: &mut CrewApp, mods: ModifiersState) {
    app.mods = mods.into();
    if !app.view_edit_click() {
        if let Some(i) = app.selection_press() {
            app.click_gesture(i, false);
        }
    }
}

pub(crate) fn click(app: &mut CrewApp, word: &str, nth: usize, mods: ModifiersState) {
    point(app, word, nth);
    press(app, mods);
    app.selection_release();
}

pub(crate) fn selected(app: &mut CrewApp) -> Option<String> {
    view(app).selected_text()
}

/// The text drawn on the selection's wash.
fn lit(app: &CrewApp) -> String {
    let bg = crate::gridsel::wash();
    let cells = app.panes[0].cells(false);
    cells.iter().filter(|c| c.bg == bg).map(|c| c.c).collect()
}

#[test]
fn a_drag_selects_and_the_clipboard_is_left_alone() {
    let _g = guards();
    let mut app = setup("alpha beta gamma delta\n", true);
    point(&mut app, "beta", 0);
    press(&mut app, PLAIN);
    assert_eq!(selected(&mut app), None, "a press selects nothing");
    point(&mut app, "gamma", 5);
    app.selection_drag();
    app.selection_release();
    assert_eq!(selected(&mut app).as_deref(), Some("beta gamma"));
    assert_eq!(lit(&app), "beta gamma", "what is lit is what is selected");
    assert!(app.cell_sel.is_none(), "one selection, not two");
    assert_eq!(crate::sysclip::text().as_deref(), Some("untouched"));
}

#[test]
fn clicks_in_a_row_take_the_word_and_the_line_and_shift_extends() {
    let _g = guards();
    let mut app = setup("alpha beta gamma delta\n", true);
    click(&mut app, "beta", 1, PLAIN);
    click(&mut app, "beta", 1, PLAIN);
    assert_eq!(selected(&mut app).as_deref(), Some("beta"));
    click(&mut app, "gamma", 5, SHIFT);
    assert_eq!(selected(&mut app).as_deref(), Some("beta gamma"));
    click(&mut app, "gamma", 5, SHIFT);
    assert_eq!(selected(&mut app).as_deref(), Some("beta gamma"));
    for _ in 0..3 {
        click(&mut app, "delta", 1, PLAIN);
    }
    let line = Some("alpha beta gamma delta");
    assert_eq!(selected(&mut app).as_deref(), line);
    assert_eq!(crate::sysclip::text().as_deref(), Some("untouched"));
}

/// A double click held and moved: by words, and a wheel turn under it does not
/// end it, as it does where the selection is made of screen cells.
#[test]
fn a_double_click_held_and_dragged_goes_by_words() {
    let _g = guards();
    let mut app = setup("alpha beta gamma delta\n", true);
    click(&mut app, "beta", 1, PLAIN);
    point(&mut app, "beta", 1);
    press(&mut app, PLAIN);
    app.drop_widened_grid_drag();
    point(&mut app, "gamma", 2);
    app.selection_drag();
    app.selection_release();
    assert_eq!(selected(&mut app).as_deref(), Some("beta gamma"));
}

#[test]
fn held_past_the_edge_the_document_scrolls_and_the_selection_follows() {
    let _g = guards();
    let lines: Vec<String> = (0..200).map(|n| format!("- item {n:03}")).collect();
    let mut app = setup(&lines.join("\n"), true);
    let rows = f32::from(app.panes[0].grid.rows);
    point(&mut app, "item 003", 0);
    press(&mut app, PLAIN);
    at(&mut app, 12.0, rows + 1.0);
    app.selection_drag();
    let ticks = |app: &mut CrewApp, from: u64, n: u64| {
        (0..n).filter(|t| app.drag_tick(from + t * 16)).count()
    };
    assert!(ticks(&mut app, 1000, 40) > 5);
    let down = view(&mut app).scroll;
    assert!(down > 5, "scrolled {down}");
    let got = selected(&mut app).unwrap();
    assert!(got.starts_with("item 003\n"), "{got:?}");
    let last = down + rows as usize - 1;
    assert!(
        got.contains(&format!("item {:03}", last - 1)),
        "{last} {got:?}"
    );
    // Level with the text again, it rests.
    at(&mut app, 12.0, 4.0);
    app.selection_drag();
    ticks(&mut app, 3000, 2);
    assert_eq!(ticks(&mut app, 4000, 20), 0);
    // To the end, and no further.
    at(&mut app, 12.0, rows + 9.0);
    app.selection_drag();
    ticks(&mut app, 5000, 400);
    assert_eq!(ticks(&mut app, 20000, 20), 0);
    assert!(selected(&mut app).unwrap().ends_with("item 199"));
    app.selection_release();
    assert_eq!(crate::sysclip::text().as_deref(), Some("untouched"));
}

/// A viewer that is only read has a selection on its lines, and its copy.
#[test]
fn a_reader_still_selects_and_copies_as_every_pane_does() {
    let _g = guards();
    let mut app = setup("alpha beta gamma delta\n", false);
    click(&mut app, "beta", 0, PLAIN);
    click(&mut app, "gamma", 4, SHIFT);
    assert_eq!(selected(&mut app), None);
    assert_eq!(app.pane_selection_text(0).as_deref(), Some("beta gamma"));
    assert_eq!(crate::sysclip::text().as_deref(), Some("beta gamma"));
}
