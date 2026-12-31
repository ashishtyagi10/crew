//! Selecting in a document being read, through the calls the mouse events,
//! the poll tick and the keys make, at words found in the drawn cells.
use crate::app::CrewApp;
use crate::pane::PaneContent;
use crate::pointer::prog::app_tests::{app_with, term_pane};
use crate::viewmouse::tests::{click, guards, point, press, PLAIN, SHIFT};
use crate::viewpane::detect::Format;
use crate::viewpane::load::Loaded;
use crate::viewpane::{LoadState, ViewPane};

pub(super) fn setup(format: Format, text: &str) -> CrewApp {
    let mut v = ViewPane::open(std::env::temp_dir().join("panesel.txt"));
    let loaded = Loaded {
        text: text.into(),
        truncated: None,
        meta: None,
        image: None,
    };
    v.state = LoadState::Ready { format, loaded };
    let mut pane = term_pane(None);
    pane.content = PaneContent::View(v);
    let mut app = app_with(vec![pane, term_pane(None)], true, 0);
    app.build_frame();
    crate::sysclip::put("untouched".into());
    app
}

fn lines(n: usize) -> String {
    let all: Vec<String> = (0..n).map(|i| format!("let row_{i:03} = {i};")).collect();
    all.join("\n")
}

pub(super) fn code(n: usize) -> CrewApp {
    setup(Format::Code { lang: "rust" }, &lines(n))
}

pub(super) fn view(app: &mut CrewApp) -> &mut ViewPane {
    match &mut app.panes[0].content {
        PaneContent::View(v) => v,
        _ => unreachable!(),
    }
}

pub(super) fn rows(app: &CrewApp) -> f32 {
    f32::from(app.panes[0].grid.rows)
}

/// The pointer on `(col, row)` of pane 0, out of range alike.
pub(super) fn at(app: &mut CrewApp, col: f32, row: f32) {
    let (x, y, cw, ch) = app.content_px(0).unwrap();
    app.cursor = (x + cw * (col + 0.5), y + ch * (row + 0.5));
    app.cursor_in = true;
}

pub(super) fn hold(app: &mut CrewApp, from: u64, ticks: u64) -> usize {
    (0..ticks).filter(|t| app.drag_tick(from + t * 16)).count()
}

pub(super) fn text(app: &CrewApp) -> Option<String> {
    app.pane_selection_text(0)
}

/// The text drawn on the selection's wash, a row a line.
pub(super) fn lit(app: &CrewApp) -> Vec<String> {
    let bg = crate::gridsel::wash();
    let mut cells = app.panes[0].cells(false);
    cells.retain(|c| c.bg == bg);
    let rows = crate::copytext::rows(cells.iter().map(|c| (c.row, c.col, c.c, c.marks)));
    let line = |m: &std::collections::BTreeMap<u16, _>| {
        let (a, b) = (*m.keys().next().unwrap(), *m.keys().next_back().unwrap());
        crate::copytext::line(m, a, b)
    };
    rows.values().map(line).collect()
}

#[test]
fn a_drag_past_the_last_row_scrolls_and_takes_the_lines_with_it() {
    let _g = guards();
    let mut app = code(200);
    at(&mut app, 2.0, 0.0);
    press(&mut app, PLAIN);
    let below = rows(&app) + 20.0;
    at(&mut app, 39.0, below);
    app.selection_drag();
    assert!(hold(&mut app, 1_000, 400) > 10, "it scrolls");
    assert!(app.selection_release());
    let got = crate::sysclip::text().unwrap();
    assert_eq!(got.lines().count(), 200, "{} rows a screen", rows(&app));
    assert_eq!(got, lines(200), "the file, with no line numbers");
    assert_eq!(hold(&mut app, 9_000, 50), 0, "let go, it is over");
}

#[test]
fn a_drag_above_the_first_row_scrolls_back() {
    let _g = guards();
    let mut app = code(200);
    view(&mut app).scroll = 100;
    let last = rows(&app) - 1.0;
    at(&mut app, 39.0, last);
    press(&mut app, PLAIN);
    at(&mut app, 6.0, -30.0);
    app.selection_drag();
    hold(&mut app, 1_000, 200);
    app.selection_release();
    let got = crate::sysclip::text().unwrap();
    assert_eq!(view(&mut app).scroll, 0);
    let n = 100 + rows(&app) as usize;
    assert_eq!(got, lines(n), "from line 1 to the one pressed");
}

/// The wheel, and a key, leave it on its words.
#[test]
fn a_scroll_leaves_it_on_its_text() {
    let _g = guards();
    let mut app = code(200);
    point(&mut app, "row_003", 0);
    press(&mut app, PLAIN);
    point(&mut app, "row_004", 6);
    app.selection_drag();
    app.selection_release();
    let want = "row_003 = 3;\nlet row_004";
    assert_eq!(text(&app).as_deref(), Some(want));
    assert_eq!(lit(&app), ["row_003 = 3;", "let row_004"], "no gutter");
    let row = |app: &CrewApp| {
        let cells = app.panes[0].cells(false);
        let hit = cells.iter().find(|c| c.bg == crate::gridsel::wash());
        hit.map(|c| c.row)
    };
    let was = row(&app).unwrap();
    app.scroll_at_cursor(-2, false);
    view(&mut app).scroll = 2;
    assert_eq!(row(&app), Some(was - 2), "the wash went with the words");
    assert_eq!(text(&app).as_deref(), Some(want));
    view(&mut app).scroll = 50;
    assert_eq!(row(&app), None, "off the screen nothing is lit");
    assert_eq!(text(&app).as_deref(), Some(want), "and it is still held");
    click(&mut app, "row_050", 6, SHIFT);
    let got = crate::sysclip::text().unwrap();
    assert!(
        got.starts_with(want) && got.ends_with("let row_050"),
        "{got}"
    );
    assert_eq!(got.lines().count(), 48);
}

/// The wheel under a held button carries the end to what came under it.
#[test]
fn the_wheel_under_a_held_drag_extends_it() {
    let _g = guards();
    let mut app = code(200);
    point(&mut app, "row_001", 0);
    press(&mut app, PLAIN);
    point(&mut app, "row_002", 6);
    app.selection_drag();
    hold(&mut app, 1_000, 2);
    view(&mut app).scroll = 10;
    assert_eq!(hold(&mut app, 1_100, 1), 1);
    let got = text(&app).unwrap();
    assert!(
        got.starts_with("row_001") && got.ends_with("row_012"),
        "{got}"
    );
}
