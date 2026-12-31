//! A taller pane with room under its text gains blank rows; a full one is
//! filled from the history (`Grid::pulled` in the vendored `grid/room.rs`).
use super::reflowfuzz_tests::dice;
use super::*;

/// Forty numbered lines, then Ctrl+L as a shell answers it, then a prompt.
fn cleared(rows: u16) -> HeadlessTerm {
    let old: String = (10..50).map(|i| format!("old{i}\r\n")).collect();
    pane(40, rows, &format!("{old}\x1b[H\x1b[2J$ ls\r\nnew\r\n$ "))
}

fn tall(t: &mut HeadlessTerm, rows: u16) {
    let cols = t.core.term.grid().columns() as u16;
    t.resize(GridSize { cols, rows });
}

fn all(t: &HeadlessTerm) -> Vec<String> {
    rows(t, -(t.history_lines() as i32))
}

#[test]
fn cleared_lines_stay_gone_when_the_pane_below_opens_and_closes() {
    let mut t = cleared(20);
    let was = (screen(&t), cursor(&t), t.history_lines(), all(&t));
    for high in [8, 20, 33] {
        tall(&mut t, high);
        assert_eq!(
            (screen(&t), cursor(&t), t.history_lines(), all(&t)),
            was,
            "{high} rows"
        );
    }
    t.feed(b"\x1b[33;1Hend");
    assert_eq!(screen(&t).len(), 33, "every new row is on the screen");
}

/// The bottom row is the prompt's: more room shows more of what came before.
#[test]
fn a_full_screen_is_filled_from_the_history() {
    let old: String = (10..50).map(|i| format!("old{i}\r\n")).collect();
    let mut t = pane(40, 8, &format!("{old}$ "));
    let was = all(&t);
    tall(&mut t, 20);
    assert_eq!((cursor(&t), t.history_lines()), ((19, 2), 21));
    assert_eq!(all(&t), was);
    // More rows than there is history: all of it comes, the rest is blank.
    tall(&mut t, 60);
    assert_eq!((cursor(&t), t.history_lines()), ((40, 2), 0));
    assert_eq!(all(&t), was);
}

/// A menu drawn down to the last row fills the screen, cursor above it or not;
/// one that ends a row short does not.
#[test]
fn text_on_the_last_row_fills_the_screen() {
    for (row, pulled) in [(8, 4), (7, 0)] {
        let mut t = cleared(8);
        t.feed(format!("\x1b7\x1b[{row};1Hmenu\x1b8").as_bytes());
        let history = t.history_lines();
        tall(&mut t, 12);
        assert_eq!(history - t.history_lines(), pulled, "menu on row {row}");
        assert_eq!(cursor(&t), (2 + pulled as i32, 2));
        t.feed(b"\x1b8@"); // the saved cursor moved with its text
        assert_eq!(rows(&t, 2 + pulled as i32)[0], "$ @");
    }
}

/// Output that ends in a newline leaves the cursor on a blank last row, and
/// that is a full screen too.
#[test]
fn a_cursor_on_a_blank_last_row_fills_the_screen() {
    let old: String = (10..50).map(|i| format!("old{i}\r\n")).collect();
    let mut t = pane(40, 8, &old);
    tall(&mut t, 12);
    assert_eq!((cursor(&t), t.history_lines()), ((11, 0), 29));
    assert_eq!(screen(&t)[0], "old39");
}

/// Scrollback at its cap, on the shell's screen and under a full-screen
/// program: every line is kept, and the screen keeps its line number.
#[test]
fn a_full_scrollback_keeps_its_oldest_lines() {
    for vim in [false, true] {
        let old: String = (100..400).map(|i| format!("old{i}\r\n")).collect();
        let mut t = pane(40, 20, "");
        t.set_scrollback(50);
        t.feed(format!("{old}\x1b[H\x1b[2J$ ").as_bytes());
        let (was, line) = (all(&t), t.screen_line());
        assert_eq!(t.history_lines(), 50);
        t.feed(if vim { b"\x1b[?1049hvim" } else { b"" });
        tall(&mut t, 30);
        t.feed(if vim { b"\x1b[?1049l" } else { b"" });
        assert_eq!((all(&t), t.screen_line()), (was, line), "vim: {vim}");
    }
}

/// `Term::resize` moves the selection on its own reckoning of the pull.
#[test]
fn a_selection_stays_on_its_text() {
    let old: String = (10..50).map(|i| format!("old{i}\r\n")).collect();
    for full in [false, true] {
        let mut t = match full {
            false => cleared(10),
            true => pane(40, 10, &format!("{old}new\r\n$ ")),
        };
        let row = if full { 8 } else { 1 };
        t.sel_start(0, row, false);
        t.sel_update(2, row);
        assert_eq!(t.sel_text().as_deref(), Some("new"));
        for high in [16, 60, 12] {
            tall(&mut t, high);
            assert_eq!(t.sel_text().as_deref(), Some("new"), "{full}, {high}");
        }
    }
}

/// Scrolled back, the first line of the view holds, whichever way it grows.
#[test]
fn a_scrolled_back_view_keeps_its_first_line() {
    let old: String = (10..50).map(|i| format!("old{i}\r\n")).collect();
    for (full, back, after) in [(false, 3, 3), (false, 30, 30), (true, 9, 1), (true, 30, 22)] {
        let mut t = match full {
            false => cleared(10),
            true => pane(40, 10, &format!("{old}$ ")),
        };
        t.scroll(back);
        let first = |t: &HeadlessTerm| rows(t, -(t.display_offset() as i32))[0].clone();
        let was = first(&t);
        tall(&mut t, 18);
        assert_eq!((first(&t), t.display_offset()), (was, after), "{full}");
    }
}

/// Text cut off under the cursor by a shorter pane is gone, not kept in a
/// spare row of the buffer to come back with the next taller one.
#[test]
fn the_rows_gained_are_blank() {
    let mut t = cleared(10);
    t.feed(b"\x1b7\x1b[7;1Hmenu\x1b8");
    for high in [5, 10] {
        tall(&mut t, high);
        assert_eq!(screen(&t), ["$ ls", "new", "$"], "{high} rows");
    }
}

/// Any text through a run of heights and widths: nothing is lost, the cursor
/// stays on its character, and with a blank row under it no line comes down.
#[test]
fn any_text_survives_a_run_of_sizes() {
    let mut next = dice(23);
    let mut held = 0;
    for case in 0..400 {
        let mut text = "gone\r\n".repeat(next(4) as usize * 9);
        text += if next(3) > 0 { "\x1b[H\x1b[2J" } else { "" };
        for i in 0..next(12) {
            let c = char::from(b'a' + i as u8);
            text.extend(std::iter::repeat_n(c, next(50) as usize));
            text += "\r\n";
        }
        text += "$ @";
        let mut t = pane(20 + next(40) as u16, 1 + next(20) as u16, &text);
        let whole = |t: &HeadlessTerm| all(t).concat();
        let was = whole(&t);
        for step in 0..6 {
            let g = t.core.term.grid();
            let (high, cols) = (g.screen_lines() as u16, g.columns() as u16);
            let room = cursor(&t).0 + 1 < i32::from(high);
            let (history, top) = (t.history_lines(), screen(&t));
            let rows = 1 + next(30) as u16;
            if step % 3 == 2 {
                let cols = 5 + next(60) as u16;
                t.resize(GridSize { cols, rows });
            } else {
                t.resize(GridSize { cols, rows });
                if rows > high && room {
                    assert_eq!((t.history_lines(), screen(&t)), (history, top));
                    held += 1;
                }
            }
            assert_eq!(whole(&t), was, "case {case}, step {step}");
            let (row, col) = cursor(&t);
            let at = super::rows(&t, row)[0].chars().nth(col.saturating_sub(1));
            let wraps = t.core.term.grid().cursor.input_needs_wrap;
            assert!(wraps || col == 0 || at == Some('@'), "case {case}: {at:?}");
        }
    }
    assert!(held > 200, "only {held} grew with room");
}
