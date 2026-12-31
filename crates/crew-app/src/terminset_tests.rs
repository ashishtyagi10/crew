//! A shell's text stands as far off its frame as a chat's does: a column
//! further in than the cell past the stroke, with its pty a column narrower
//! (glass survey C#6) — and every pane's content sits in the middle of the
//! px its cells leave (D-H2). `linkclick_tests` holds clicks to the cell
//! drawn.
use crate::app::CrewApp;
use crate::pane::{Pane, PaneContent, TermPane};
use crew_term::{GridSize, PtyTerm};

const CELL: (f32, f32) = (8.0, 17.0);

pub(super) fn term_pane() -> Pane {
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
    Pane {
        glide: crate::glide::Glide::default(),
        content,
        grid,
        rect: crate::layout::Rect {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        },
        label: None,
        name: None,
        dir: None,
        activity: false,
        bell: false,
        hidden: false,
        attention: None,
        born_ms: 0,
        uid: crate::paneaddr::next_uid(),
        zoom: None,
        tab: 0,
    }
}

#[test]
fn a_shell_starts_a_column_further_in_and_is_a_column_narrower() {
    let mut app = CrewApp {
        geo_override: Some((CELL.0, CELL.1, 1280.0, 720.0, 1.0)),
        ..Default::default()
    };
    app.panes = vec![term_pane()];
    app.input.focused = false;
    app.reconcile_grid();
    let scenes = app.build_frame();
    let p = &app.panes[0];
    let (inner, _) = crate::layout::card_inner_cells(p.rect.w, p.rect.h, CELL.0, CELL.1);
    assert_eq!(p.grid.cols, inner - 1, "the pty gives the column back");
    let (ox, oy) = super::slack(p.rect, CELL.0, CELL.1);
    let content = scenes
        .iter()
        .find(|s| !s.bordered && !s.overlay && s.y == p.rect.y + CELL.1 + oy)
        .expect("the shell's content scene");
    assert_eq!(
        content.x,
        p.rect.x + 2.0 * CELL.0 + ox,
        "a cell and a half off the stroke, and half the slack"
    );
}

/// What a card's whole cells leave over is split either side of the
/// content, in whole px: all of it fell right and below, so a composer
/// stood 8px off the left rule and 15 off the right (glass survey D-H2).
#[test]
fn the_content_sits_in_the_middle_of_its_card() {
    let r = crate::layout::Rect {
        x: 100.0,
        y: 50.0,
        w: 10.0 * CELL.0 + 7.0,
        h: 6.0 * CELL.1 + 11.0,
    };
    assert_eq!(super::slack(r, CELL.0, CELL.1), (3.0, 5.0));
    let mut p = term_pane();
    p.rect = r;
    let (x, y) = super::origin(&p, CELL.0, CELL.1);
    assert_eq!((x, y), (r.x + 2.0 * CELL.0 + 3.0, r.y + CELL.1 + 5.0));
}

/// A shell's card is as wide as its frame, not its pty: its `×` lands in
/// the button target the click resolves (`cardchrome::btn_rect`), the same
/// distance from the corner as every other pane's. Built from the pty's
/// columns it stood a cell further in (glass survey G4).
#[test]
fn a_shells_buttons_sit_in_their_targets() {
    let mut app = CrewApp {
        geo_override: Some((CELL.0, CELL.1, 1280.0, 720.0, 1.0)),
        ..Default::default()
    };
    app.panes = vec![term_pane()];
    app.input.focused = false;
    app.reconcile_grid();
    app.build_frame();
    let p = &app.panes[0];
    let (inner, _) = crate::layout::card_inner_cells(p.rect.w, p.rect.h, CELL.0, CELL.1);
    assert_eq!(crate::panefit::frame_cells(p).0, inner);
    let bar = crate::panecard::Bar {
        min_btn: true,
        ..Default::default()
    };
    let card = crate::panecardglow::pane_card_glowing(p, &bar);
    let x = card
        .iter()
        .find(|c| c.row == 0 && c.c == '\u{00d7}')
        .map(|c| c.col);
    let target = crate::cardchrome::close_btn_rect(p.rect, CELL.0, CELL.1);
    let at = target.map(|r| ((r.x - p.rect.x) / CELL.0).round() as u16 + 1);
    assert_eq!(x, at, "the × is the middle of its target");
}

#[path = "panenarrow_tests.rs"]
mod narrow;
