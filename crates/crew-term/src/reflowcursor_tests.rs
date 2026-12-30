//! The cursor and the saved cursor through a change of width (see
//! `reflowroom_tests`).
use super::*;

/// Where DECRC lands after `size` columns, with DECSC sent at `at`.
fn restored(t: &mut HeadlessTerm, at: &str, size: u16) -> (i32, usize) {
    t.feed(format!("\x1b7{at}\x1b7").as_bytes());
    // Back on the prompt, the last line of text: the saved place is not it.
    let last = screen(t).len();
    t.feed(format!("\x1b[{last};3H").as_bytes());
    wide(t, size);
    t.feed(b"\x1b8");
    cursor(t)
}

/// DECSC / DECRC: a place saved on the screen moves with its text.
#[test]
fn a_saved_cursor_stays_on_its_text() {
    // The prompt, `short`, the first row of a line that wraps, the top.
    for (at, narrow) in [(5, 8), (4, 7), (3, 4), (1, 0)] {
        let mut t = pane(40, 12, LS);
        let got = restored(&mut t, &format!("\x1b[{at};3H"), 10);
        assert_eq!(got, (narrow, 2), "row {at}, narrow");
    }
    // The prompt, a row that merges into the one above, the row above it.
    for (at, back) in [(9, 4), (6, 2), (5, 2), (1, 0)] {
        let mut t = pane(40, 12, LS);
        wide(&mut t, 10);
        let got = restored(&mut t, &format!("\x1b[{at};3H"), 40);
        assert_eq!(got, (back, 2), "row {at}, wide");
    }
    // Two lines go off the top of seven rows, and the place goes up with them.
    let mut t = pane(40, 7, LS);
    assert_eq!(restored(&mut t, "\x1b[4;3H", 10), (5, 2));
}

/// A cursor whose character moves onto the row above goes there; the text
/// under it holds still and nothing comes down from the history.
#[test]
fn a_cursor_on_a_half_merged_row_follows_its_character() {
    let old = "old\r\n".repeat(20);
    let mut t = pane(
        10,
        12,
        &format!("{old}\x1b[H\x1b[2Jaaaaaaaaaabbbbbbbbbbccc\x1b[2;3H"),
    );
    let history = t.history_lines();
    wide(&mut t, 15);
    assert_eq!(screen(&t), ["aaaaaaaaaabbbbb", "bbbbbccc"]);
    assert_eq!((cursor(&t), t.history_lines()), ((0, 12), history));
}

/// A line that begins in the history, blank rows under it: wider, its rows on
/// the screen join that beginning. The line comes down, so that nothing on the
/// screen (the cursor above all) goes off its top.
#[test]
fn a_line_that_joins_its_start_in_the_history_comes_down() {
    let text = "aaaaaaaaaabbbbbbbbbbccccc\r\nddd";
    for (cols, joined) in [
        (15, vec!["aaaaaaaaaabbbbb", "bbbbbccccc"]),
        (25, vec!["aaaaaaaaaabbbbbbbbbbccccc"]),
        (40, vec!["aaaaaaaaaabbbbbbbbbbccccc"]),
    ] {
        // Home on a `b`, on a `c`, and on the line under them all.
        for (at, col) in [("1;3", 12), ("2;3", 22), ("3;3", 2)] {
            let mut t = room_under(text, at);
            assert_eq!(
                (screen(&t)[0].as_str(), t.history_lines()),
                ("bbbbbbbbbb", 1)
            );
            wide(&mut t, cols);
            let mut want: Vec<String> = joined.iter().map(|s| s.to_string()).collect();
            want.push("ddd".into());
            assert_eq!(screen(&t), want, "{cols} columns, cursor {at}");
            let row = if at == "3;3" {
                joined.len()
            } else {
                col / cols as usize
            };
            let col = if at == "3;3" { 2 } else { col % cols as usize };
            assert_eq!((cursor(&t), t.history_lines()), ((row as i32, col), 0));
            if at == "3;3" {
                t.feed(b"\x1b8"); // saved there too
                assert_eq!(cursor(&t), (row as i32, col), "{cols} columns, saved");
            }
        }
    }
}

/// No blank row under it all: the cursor's cell joins its line's start, and
/// the last line used to be cut off to make room for that.
#[test]
fn a_full_screen_loses_no_line_to_the_cursor() {
    // The line starts in the history; and on the screen, the cursor a row down.
    for (high, home) in [(3, "1;3"), (4, "2;3")] {
        let text = format!("aaaaaaaaaabbbbbbbb\r\nX\r\nY\x1b[{home}H");
        let mut t = pane(10, high, &text);
        wide(&mut t, 15);
        let all = rows(&t, -(t.history_lines() as i32));
        assert_eq!(all, ["aaaaaaaaaabbbbb", "bbb", "X", "Y"], "{high} rows");
    }
}

/// `text` at 10 columns with its first row in the history, 3 blank rows under
/// it, the cursor and the saved cursor `at`.
fn room_under(text: &str, at: &str) -> HeadlessTerm {
    let t = pane(10, 6, &format!("{text}\x1b[6;1H\n\x1b[{at}H\x1b7"));
    assert_eq!(rows(&t, -1)[0], "aaaaaaaaaa");
    t
}
