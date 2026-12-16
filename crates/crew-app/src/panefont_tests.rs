//! `/font pane`: a shell's text in its own size, inside a card that keeps
//! the window's.
use crate::app::CrewApp;
use crate::pane::{Pane, PaneContent, TermPane};
use crew_render::TextSize;
use crew_term::{GridSize, PtyTerm};

/// The window's cell: what 14 px makes at a leading of 1.25.
const CELL: (f32, f32) = (8.0, 18.0);
const LEADING: f32 = 1.25;

fn shell() -> Pane {
    let grid = GridSize { cols: 40, rows: 8 };
    let pty = PtyTerm::spawn_in(grid, "/bin/cat", &[], Some(&std::env::temp_dir())).unwrap();
    let input = pty.writer();
    let content = PaneContent::Terminal(Box::new(TermPane {
        pty,
        input,
        cmd: None,
        cmd_since: None,
        tail: Default::default(),
        read_at: 0,
        spans: Default::default(),
        trail: Default::default(),
        find: None,
        copy: None,
        claude_file: None,
        images: Default::default(),
    }));
    let mut p = crate::testpane::blank(content, grid);
    p.uid = crate::paneaddr::next_uid();
    p
}

/// One shell, laid out, its text `px` physical px if given.
fn app(px: Option<f32>) -> CrewApp {
    let mut app = CrewApp {
        geo_override: Some((CELL.0, CELL.1, 1280.0, 720.0, 1.0)),
        ..Default::default()
    };
    app.panes = vec![shell()];
    app.input.focused = false;
    super::set(app.panes[0].uid, px);
    super::resolve(&app.panes, 1.0, |px| TextSize::measured(px, LEADING, 1.0));
    app.reconcile_grid();
    app.build_frame();
    app
}

#[test]
fn a_bigger_shell_keeps_its_card_and_fits_fewer_cells_in_it() {
    let app = app(Some(20.0));
    let p = &app.panes[0];
    let (pw, ph) = super::cell(p, CELL.0, CELL.1);
    assert_eq!((pw, ph), (12.0, 25.0));
    let inner = crate::layout::card_inner_cells(p.rect.w, p.rect.h, CELL.0, CELL.1);
    assert_eq!(
        crate::panefit::frame_cells(p),
        inner,
        "the card is the window's"
    );
    let fit = |n: u16, w: f32, o: f32| (f32::from(n) * w / o).floor() as u16;
    assert_eq!(
        p.grid.cols,
        fit(inner.0, CELL.0, pw) - 1,
        "less one for the inset"
    );
    assert_eq!(p.grid.rows, fit(inner.1, CELL.1, ph));
    assert!(p.grid.cols < inner.0 - 1);
}

#[test]
fn its_content_is_drawn_in_its_own_size_and_its_frame_is_not() {
    let mut app = app(Some(20.0));
    let scenes = app.build_frame();
    let p = &app.panes[0];
    let own = super::size(p);
    assert!(own.is_some());
    let content: Vec<_> = scenes.iter().filter(|s| s.font.is_some()).collect();
    assert_eq!(content.len(), 1, "the content scene, alone");
    assert_eq!(content[0].font, own);
    let (ox, _) = crate::panefit::slack(p.rect, CELL.0, CELL.1);
    // Past the frame's cell (the window's), then the inset in its own.
    assert_eq!(content[0].x, p.rect.x + CELL.0 + ox + 12.0);
}

#[test]
fn a_click_lands_on_the_cell_drawn_under_it() {
    let mut app = app(Some(20.0));
    let p = &app.panes[0];
    let (x, y) = crate::panefit::origin(p, CELL.0, CELL.1);
    // The middle of row 2, column 3, in 12×25 cells.
    app.cursor = (x + 3.5 * 12.0, y + 2.5 * 25.0);
    assert_eq!(app.cursor_rowcol(0), Some((2, 3)));
}

#[test]
fn the_windows_own_size_lays_out_as_no_size_at_all() {
    let plain = app(None);
    let same = app(Some(14.0));
    let (a, b) = (&plain.panes[0], &same.panes[0]);
    assert_eq!((a.grid.cols, a.grid.rows), (b.grid.cols, b.grid.rows));
    assert_eq!(
        crate::panefit::frame_cells(a),
        crate::panefit::frame_cells(b)
    );
    let (ca, cb) = (
        crate::panefit::origin(a, CELL.0, CELL.1),
        crate::panefit::origin(b, CELL.0, CELL.1),
    );
    assert_eq!(ca, cb);
}

#[test]
fn the_command_sets_clamps_and_resets_the_focused_shell() {
    let mut app = app(None);
    app.focused = 0;
    app.pane_font_cmd("20");
    assert_eq!(super::pt(&app.panes[0]), Some(20.0));
    app.pane_font_cmd("99");
    assert_eq!(super::pt(&app.panes[0]), Some(32.0), "the window's bounds");
    app.pane_font_cmd("big");
    assert_eq!(
        super::pt(&app.panes[0]),
        Some(32.0),
        "a typo changes nothing"
    );
    app.pane_font_cmd("reset");
    assert_eq!(super::pt(&app.panes[0]), None);
    app.set_font_cmd("pane 18");
    assert_eq!(super::pt(&app.panes[0]), Some(18.0), "reached from /font");
}
