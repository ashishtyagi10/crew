use crate::{GridSize, HeadlessTerm, TermModel, TextRead};

fn read(t: &HeadlessTerm, history: bool, unwrap: bool, cap: usize) -> (String, usize) {
    t.buffer_text(TextRead {
        history,
        unwrap,
        cap,
    })
}

/// A 10-column pane: `abcdefghi jklm` wraps after the space. Unwrapped,
/// the line comes back whole, the space at the wrap column kept; without
/// `unwrap`, the rows as drawn (the first right-trimmed).
#[test]
fn unwrap_joins_a_soft_wrap_and_keeps_the_space_at_the_edge() {
    let mut t = HeadlessTerm::new(GridSize { cols: 10, rows: 4 });
    t.feed(b"abcdefghi jklm\r\nnext");
    assert_eq!(read(&t, false, true, 100).0, "abcdefghi jklm\nnext");
    assert_eq!(read(&t, false, false, 100).0, "abcdefghi\njklm\nnext");
}

/// A hard newline at exactly the width is two lines even unwrapped.
#[test]
fn a_full_row_then_a_newline_is_not_joined() {
    let mut t = HeadlessTerm::new(GridSize { cols: 10, rows: 3 });
    t.feed(b"0123456789\r\nnext");
    assert_eq!(read(&t, false, true, 100).0, "0123456789\nnext");
}

/// History reads the lines scrolled off; the screen alone does not. The
/// cap keeps the newest and counts what it cut. Reading moves no view.
#[test]
fn history_and_the_cap_and_the_view_stays_put() {
    let mut t = HeadlessTerm::new(GridSize { cols: 10, rows: 2 });
    t.feed(b"one\r\ntwo\r\nthree\r\nfour");
    t.scroll(1);
    let off = t.display_offset();
    assert_eq!(read(&t, false, false, 100).0, "three\nfour");
    assert_eq!(
        read(&t, true, false, 100),
        ("one\ntwo\nthree\nfour".into(), 0)
    );
    assert_eq!(read(&t, true, false, 3), ("two\nthree\nfour".into(), 1));
    assert_eq!(t.display_offset(), off);
}
