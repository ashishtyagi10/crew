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

/// The same with that row above in the history: it comes down for the cursor.
#[test]
fn a_cursor_whose_character_moves_into_the_history_brings_it_back() {
    let mut t = pane(
        10,
        3,
        "aaaaaaaaaabbbbbbbbbbccccccccccddd\x1b[2;1H\x1b[J\x1b[1;3H",
    );
    assert_eq!(t.history_lines(), 1);
    wide(&mut t, 15);
    assert_eq!(screen(&t), ["aaaaaaaaaabbbbb", "bbbbb"]);
    assert_eq!((cursor(&t), t.history_lines()), ((0, 12), 0));
}
