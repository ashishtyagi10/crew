use super::*;
use crew_term::{CopySel, GridSize, PtyTerm, TermModel};

const ROWS: u16 = 6;

/// A terminal on `/bin/cat` (which says nothing on its own, so the buffer is
/// exactly `text`), `ROWS` tall.
pub(super) fn cat(text: &str) -> PtyTerm {
    let grid = GridSize {
        cols: 20,
        rows: ROWS,
    };
    let mut pty = PtyTerm::spawn_in(grid, "/bin/cat", &[], Some(&std::env::temp_dir())).unwrap();
    pty.feed(text.as_bytes());
    pty
}

fn long() -> String {
    (0..40).map(|i| format!("row {i:02} text\r\n")).collect()
}

/// The text of the caret's line.
fn under(m: &CopyMode, pty: &PtyTerm) -> String {
    let g = (m.caret.line - pty.screen_line() as i64) as i32;
    pty.copy_line(g)
        .iter()
        .collect::<String>()
        .trim_end()
        .into()
}

#[test]
fn it_starts_on_the_programs_cursor() {
    let mut pty = cat("one\r\ntwo");
    let m = CopyMode::enter(&mut pty, ROWS);
    assert_eq!(
        (m.caret.line, m.caret.col),
        (pty.screen_line() as i64 + 1, 3)
    );
    assert_eq!(under(&m, &pty), "two");
}

#[test]
fn v_then_motion_selects_characters() {
    let mut pty = cat("alpha beta\r\ngamma delta");
    let mut m = CopyMode::enter(&mut pty, ROWS);
    m.go(&mut pty, ROWS, Motion::Up);
    m.go(&mut pty, ROWS, Motion::LineStart);
    m.select(&mut pty, CopySel::Char);
    m.go(&mut pty, ROWS, Motion::WordEnd);
    assert_eq!(pty.sel_text().as_deref(), Some("alpha"));
    assert_eq!(m.sel.map(|s| s.0), Some(CopySel::Char));
}

#[test]
fn a_backward_selection_keeps_both_end_cells() {
    let mut pty = cat("alpha beta");
    let mut m = CopyMode::enter(&mut pty, ROWS);
    m.go(&mut pty, ROWS, Motion::Left);
    m.select(&mut pty, CopySel::Char);
    m.go(&mut pty, ROWS, Motion::WordBack);
    assert_eq!(pty.sel_text().as_deref(), Some("beta"), "no cell lost");
}

#[test]
fn capital_v_selects_whole_lines_and_ctrl_v_a_block() {
    let mut pty = cat("alpha beta\r\ngamma delta\r\nzeta");
    let mut m = CopyMode::enter(&mut pty, ROWS);
    m.go(&mut pty, ROWS, Motion::Top);
    m.select(&mut pty, CopySel::Line);
    m.go(&mut pty, ROWS, Motion::Down);
    assert_eq!(m.sel.map(|s| s.0), Some(CopySel::Line));
    assert_eq!(pty.sel_text().as_deref(), Some("alpha beta\ngamma delta\n"));
    // The same anchor, now a rectangle two columns wide.
    m.select(&mut pty, CopySel::Block);
    m.go(&mut pty, ROWS, Motion::Right);
    m.go(&mut pty, ROWS, Motion::Right);
    assert_eq!(m.sel.map(|s| s.0), Some(CopySel::Block));
    assert_eq!(pty.sel_text().as_deref(), Some("alp\ngam"));
}

#[test]
fn the_same_selection_key_again_ends_it() {
    let mut pty = cat("alpha");
    let mut m = CopyMode::enter(&mut pty, ROWS);
    m.go(&mut pty, ROWS, Motion::LineStart);
    m.select(&mut pty, CopySel::Char);
    assert_eq!(pty.sel_text().as_deref(), Some("a"));
    m.select(&mut pty, CopySel::Char);
    assert!(m.sel.is_none());
    assert_eq!(pty.sel_text(), None);
}

#[test]
fn moving_above_the_view_scrolls_it_and_the_caret_stays_visible() {
    let mut pty = cat(&long());
    let mut m = CopyMode::enter(&mut pty, ROWS);
    assert_eq!(pty.display_offset(), 0);
    m.go(&mut pty, ROWS, Motion::Top);
    assert_eq!(under(&m, &pty), "row 00 text");
    assert_eq!(m.row(&pty, ROWS), Some(0), "the oldest line is the top row");
    assert_eq!(pty.display_offset(), pty.history_lines());
    for _ in 0..3 {
        m.go(&mut pty, ROWS, Motion::Down);
    }
    assert_eq!(m.row(&pty, ROWS), Some(3), "walking down inside the view");
    assert_eq!(under(&m, &pty), "row 03 text");
    for _ in 0..6 {
        m.go(&mut pty, ROWS, Motion::Down);
    }
    assert_eq!(
        m.row(&pty, ROWS),
        Some(ROWS - 1),
        "below the view: last row"
    );
    assert_eq!(under(&m, &pty), "row 09 text");
}

#[test]
fn capital_g_returns_to_the_bottom_of_the_buffer() {
    let mut pty = cat(&long());
    let mut m = CopyMode::enter(&mut pty, ROWS);
    m.go(&mut pty, ROWS, Motion::Top);
    m.go(&mut pty, ROWS, Motion::Bottom);
    assert_eq!(pty.display_offset(), 0);
    assert_eq!(m.row(&pty, ROWS), Some(ROWS - 1));
}

#[test]
fn output_while_reading_neither_moves_the_caret_off_its_text_nor_snaps_to_the_bottom() {
    let mut pty = cat(&long());
    let mut m = CopyMode::enter(&mut pty, ROWS);
    m.go(&mut pty, ROWS, Motion::Top);
    for _ in 0..4 {
        m.go(&mut pty, ROWS, Motion::Down);
    }
    let before = under(&m, &pty);
    pty.feed(b"new 1\r\nnew 2\r\nnew 3\r\n");
    assert_eq!(under(&m, &pty), before, "the caret stays on its text");
    assert!(pty.display_offset() > 0, "the view was not yanked down");
    assert_eq!(m.row(&pty, ROWS), Some(4), "and it has not moved on screen");
}

#[test]
fn leaving_clears_the_selection_and_goes_back_to_the_bottom() {
    let mut pty = cat(&long());
    let mut m = CopyMode::enter(&mut pty, ROWS);
    m.go(&mut pty, ROWS, Motion::Top);
    m.select(&mut pty, CopySel::Line);
    assert!(pty.sel_text().is_some());
    CopyMode::leave(&mut pty);
    assert_eq!((pty.display_offset(), pty.sel_text()), (0, None));
}

#[test]
fn a_caret_and_anchor_whose_lines_left_a_full_scrollback_are_held_on_its_top() {
    let mut pty = cat("");
    pty.set_scrollback(10);
    pty.feed(long().as_bytes());
    let mut m = CopyMode::enter(&mut pty, ROWS);
    m.go(&mut pty, ROWS, Motion::Top);
    m.select(&mut pty, CopySel::Char);
    let first = |p: &PtyTerm| p.screen_line() as i64 + i64::from(p.copy_span().0);
    assert_eq!(m.caret.line, first(&pty));
    // 30 more lines: the scrollback drops that many from its top.
    pty.feed(long().as_bytes());
    assert!(
        m.caret.line < first(&pty),
        "the line is gone from the buffer"
    );
    m.clamp(&pty);
    assert_eq!(m.caret.line, first(&pty), "caret held on the new top");
    assert_eq!(m.sel.unwrap().1.line, first(&pty), "and so is the anchor");
    // And a motion from there works on text that exists.
    m.go(&mut pty, ROWS, Motion::Down);
    assert_eq!(m.caret.line, first(&pty) + 1);
    assert!(!under(&m, &pty).is_empty());
}
