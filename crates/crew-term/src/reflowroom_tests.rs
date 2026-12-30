//! A change of width reflows into the blank rows under the cursor before it
//! pushes anything off the top (`vendor/alacritty_terminal/src/grid/room.rs`).
use crate::model::{GridSize, HeadlessTerm, TermModel};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line};

/// Two lines that wrap below 40 columns, then a prompt: 5 rows of 12.
const LS: &str = "$ ls\r\naaaaaaaaaabbbbbbbbbbcccccccccc\r\nddddddddddeeeeeeeeeeff\r\nshort\r\n$ ";

fn pane(cols: u16, rows: u16, text: &str) -> HeadlessTerm {
    let mut t = HeadlessTerm::new(GridSize { cols, rows });
    t.feed(text.as_bytes());
    t
}

fn wide(t: &mut HeadlessTerm, cols: u16) {
    let rows = t.core.term.grid().screen_lines() as u16;
    t.resize(GridSize { cols, rows });
}

/// Lines `from..` of the buffer down to the last one with text.
fn rows(t: &HeadlessTerm, from: i32) -> Vec<String> {
    let g = t.core.term.grid();
    let row = |l| (0..g.columns()).map(move |c| g[Line(l)][Column(c)].c);
    let mut out: Vec<String> = (from..g.screen_lines() as i32)
        .map(|l| row(l).collect::<String>().trim_end().to_string())
        .collect();
    out.truncate(out.iter().rposition(|r| !r.is_empty()).map_or(0, |i| i + 1));
    out
}

fn screen(t: &HeadlessTerm) -> Vec<String> {
    rows(t, 0)
}

fn cursor(t: &HeadlessTerm) -> (i32, usize) {
    let p = t.core.term.grid().cursor.point;
    (p.line.0, p.column.0)
}

const LS_10: [&str; 9] = [
    "$ ls",
    "aaaaaaaaaa",
    "bbbbbbbbbb",
    "cccccccccc",
    "dddddddddd",
    "eeeeeeeeee",
    "ff",
    "short",
    "$",
];

#[test]
fn a_narrower_pane_wraps_into_its_blank_rows() {
    let mut t = pane(40, 12, LS);
    let before = screen(&t);
    wide(&mut t, 10);
    assert_eq!(screen(&t), LS_10);
    assert_eq!((cursor(&t), t.history_lines()), ((8, 2), 0));
    wide(&mut t, 40);
    assert_eq!(screen(&t), before);
    assert_eq!((cursor(&t), t.history_lines()), ((4, 2), 0));
}

/// Seven rows: two are blank and four are needed, so two lines go.
#[test]
fn only_what_the_blank_rows_cannot_hold_leaves_the_top() {
    let mut t = pane(40, 7, LS);
    wide(&mut t, 10);
    assert_eq!(screen(&t), LS_10[2..]);
    assert_eq!((cursor(&t), t.history_lines()), ((6, 2), 2));
}

/// With no blank row under the prompt it is the bottom that holds still, and
/// the history fills the screen again on the way back.
#[test]
fn a_full_screen_keeps_its_prompt_at_the_bottom() {
    let mut t = pane(40, 5, LS);
    let before = screen(&t);
    wide(&mut t, 10);
    assert_eq!((cursor(&t), t.history_lines()), ((4, 2), 4));
    wide(&mut t, 40);
    assert_eq!(screen(&t), before);
    assert_eq!((cursor(&t), t.history_lines()), ((4, 2), 0));
}

/// Not even when they rewrap themselves: only the screen's rows use the room.
#[test]
fn cleared_lines_do_not_come_back_down() {
    let old = "a line long enough to wrap\r\n".repeat(8);
    let mut t = pane(40, 12, &format!("{old}\x1b[H\x1b[2J{LS}"));
    let (before, history) = (screen(&t), t.history_lines());
    wide(&mut t, 10);
    assert_eq!(screen(&t), LS_10);
    assert!(t.history_lines() > history, "the old lines wrapped");
    wide(&mut t, 40);
    assert_eq!((screen(&t), t.history_lines()), (before, history));
}

/// A half-typed command longer than the narrow width used to leave the pane
/// blank after the way back, its text one line up.
#[test]
fn a_long_typed_line_is_there_after_the_way_back() {
    let typed = format!("$ {}", "word ".repeat(8));
    let mut t = pane(100, 12, &typed);
    wide(&mut t, 8);
    assert_eq!(cursor(&t), (5, 2));
    wide(&mut t, 100);
    assert_eq!(screen(&t), [typed.trim_end()]);
    assert_eq!((cursor(&t), t.history_lines()), ((0, 42), 0));
}

/// The same line on a one-row screen has no blank row to use: its start is in
/// the history when the pane widens, to more room than it needs or just enough.
#[test]
fn a_line_that_starts_in_the_history_comes_back_whole() {
    for (cols, at) in [(100, 20), (20, 19)] {
        let mut t = pane(cols, 1, "$ one two three four");
        wide(&mut t, 8);
        assert_eq!((screen(&t), t.history_lines()), (vec!["four".into()], 2));
        wide(&mut t, cols);
        assert_eq!(screen(&t), ["$ one two three four"]);
        assert_eq!((cursor(&t), t.history_lines()), ((0, at), 0));
    }
}

/// The shell under a full-screen program: its screen reflows out of reach.
#[test]
fn the_screen_under_a_full_screen_program_keeps_its_top() {
    let mut t = pane(40, 12, &format!("{LS}\x1b[?1049hvim"));
    wide(&mut t, 10);
    t.feed(b"\x1b[?1049l");
    assert_eq!(screen(&t), LS_10);
    assert_eq!((cursor(&t), t.history_lines()), ((8, 2), 0));
}

/// A completion menu under the prompt: only rows under ALL the text are room.
#[test]
fn text_under_the_cursor_is_not_room() {
    let menu = "$ ls\r\naaaaaaaaaabbbbb\r\nx\x1b[1;5H";
    let mut t = pane(40, 6, menu);
    wide(&mut t, 10);
    assert_eq!(screen(&t), ["$ ls", "aaaaaaaaaa", "bbbbb", "x"]);
    assert_eq!(cursor(&t), (0, 4));
    wide(&mut t, 40);
    assert_eq!(screen(&t), ["$ ls", "aaaaaaaaaabbbbb", "x"]);
    assert_eq!((cursor(&t), t.history_lines()), ((0, 4), 0));
}

/// Scrolled back, a view that ends in the blank rows keeps its first line; one
/// that ends in the text keeps its last, as every reflow does.
#[test]
fn a_scrolled_back_view_keeps_its_lines() {
    let old: String = (0..30).map(|i| format!("old{i}\r\n")).collect();
    for (back, row, line) in [(3, 0, "old27"), (9, 11, "ff")] {
        let mut t = pane(40, 12, &format!("{old}\x1b[H\x1b[2J{LS}"));
        t.scroll(back);
        let at = |t: &HeadlessTerm| rows(t, row - t.display_offset() as i32)[0].clone();
        assert!(at(&t).ends_with(line), "{}", at(&t));
        wide(&mut t, 20);
        assert!(at(&t).ends_with(line), "{back} back, narrow: {}", at(&t));
        wide(&mut t, 40);
        assert!(at(&t).ends_with(line), "{back} back, wide: {}", at(&t));
        assert_eq!(t.display_offset(), back as usize);
    }
}

#[path = "reflowfuzz_tests.rs"]
mod reflowfuzz_tests;

#[path = "reflowcursor_tests.rs"]
mod reflowcursor_tests;
