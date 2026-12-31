//! Mode 2027 through the parser: an emoji of several characters is one
//! two-column cell while a program has the mode on, and several cells, as
//! ever, while none has.
use super::*;

const FAMILY: &str = "👨\u{200d}👩\u{200d}👧";

fn term(cols: u16, rows: u16, on: bool) -> HeadlessTerm {
    let mut t = HeadlessTerm::new(GridSize { cols, rows });
    t.feed(if on { b"\x1b[?2027h" } else { b"" });
    t
}

/// Where the cursor is, one-based `(row, column)`, as a program is told it.
fn at(t: &mut HeadlessTerm) -> (u16, u16) {
    t.feed(b"\x1b[6n");
    let r = t.take_replies().unwrap();
    let (y, x) = r[2..r.len() - 1].split_once(';').unwrap();
    (y.parse().unwrap(), x.parse().unwrap())
}

/// Every drawn cell of row `row` as `(column, text)`.
fn row(t: &HeadlessTerm, row: u16) -> Vec<(u16, String)> {
    let cells = t.cells(false).into_iter().filter(|c| c.row == row);
    cells
        .filter(|c| c.c != ' ')
        .map(|c| (c.col, std::iter::once(c.c).chain(c.marks.chars()).collect()))
        .collect()
}

#[test]
fn each_emoji_is_two_columns_with_the_mode_and_as_before_without_it() {
    for (s, before) in [
        ("⚠\u{fe0f}", 1),
        ("1\u{fe0f}\u{20e3}", 1),
        ("👍🏽", 4),
        ("☝🏽", 3),
        (FAMILY, 6),
        ("🏳\u{fe0f}\u{200d}🌈", 3),
        ("❤\u{fe0f}\u{200d}🔥", 3),
        ("🤷🏽\u{200d}♀\u{fe0f}", 5),
        ("🤷🏽\u{200d}♀", 5),
        ("🏴\u{200d}☠\u{fe0f}", 3),
    ] {
        for (on, columns) in [(true, 2), (false, before)] {
            let mut t = term(20, 2, on);
            t.feed(format!("{s}|").as_bytes());
            assert_eq!(at(&mut t), (1, columns + 2), "{s}, mode {on}");
            let cells = row(&t, 0);
            assert_eq!(cells.last().unwrap(), &(columns, "|".to_string()), "{s}");
            if on {
                assert_eq!(cells[0], (0, s.to_string()));
                assert_eq!(cells.len(), 2, "{s} is one cell");
            }
        }
    }
}

/// A joiner, a tone or a selector with nothing to join changes nothing.
#[test]
fn what_is_not_one_emoji_keeps_its_cells() {
    for s in [
        "漢\u{200d}👍",
        "漢🏽",
        "a\u{fe0f}",
        "🇮🇳",
        "e\u{301}x",
        "👍👍",
        "👍♀",
        "1\u{200d}♀",
    ] {
        let (mut on, mut off) = (term(20, 2, true), term(20, 2, false));
        for t in [&mut on, &mut off] {
            t.feed(s.as_bytes());
        }
        assert_eq!(at(&mut on), at(&mut off), "{s}");
        assert_eq!(row(&on, 0), row(&off, 0), "{s}");
    }
    let mut t = term(20, 2, true);
    t.feed("🏽".as_bytes());
    assert_eq!(at(&mut t), (1, 3), "a tone alone at the row's start");
}

/// The bytes arrive however the pty cuts them.
#[test]
fn an_emoji_cut_at_every_byte_is_still_one() {
    let mut t = term(20, 2, true);
    for b in format!("{FAMILY}x").as_bytes() {
        t.feed(&[*b]);
    }
    assert_eq!(row(&t, 0), [(0, FAMILY.into()), (2, "x".into())]);
}

/// opencode's composer: each emoji is written at the column after the last,
/// two on, then the next letter there.
#[test]
fn what_opencode_types_leaves_no_strays() {
    let bytes = format!("\x1b[1;3H{FAMILY}\x1b[1;5HZ\x1b[1;6H👍🏽\x1b[1;8HY");
    let mut t = term(20, 2, true);
    t.feed(bytes.as_bytes());
    let want = [
        (2, FAMILY.to_string()),
        (4, "Z".into()),
        (5, "👍🏽".into()),
        (7, "Y".into()),
    ];
    assert_eq!(row(&t, 0), want);
}

#[test]
fn an_emoji_that_does_not_fit_the_row_starts_the_next() {
    let mut t = term(4, 3, true);
    t.feed("abc⚠\u{fe0f}d".as_bytes());
    assert_eq!(row(&t, 0).len(), 3);
    assert_eq!(row(&t, 1), [(0, "⚠\u{fe0f}".into()), (2, "d".into())]);
    assert!(t.wrapped_rows()[0], "one line, for a copy and a reflow");
    // With line wrap off there is no next row for it: it stays, narrow.
    let mut t = term(4, 3, true);
    t.feed("\x1b[?7labc⚠\u{fe0f}".as_bytes());
    assert_eq!(row(&t, 0).last().unwrap(), &(3, "⚠\u{fe0f}".into()));
    assert!(row(&t, 1).is_empty());
}

/// In insert mode the row moves over by the second column too.
#[test]
fn insert_mode_makes_room_for_both_columns() {
    let mut t = term(10, 2, true);
    t.feed("xyz\x1b[1;1H\x1b[4h⚠\u{fe0f}".as_bytes());
    assert_eq!(
        row(&t, 0),
        [
            (0, "⚠\u{fe0f}".into()),
            (2, "x".into()),
            (3, "y".into()),
            (4, "z".into())
        ]
    );
}

/// The second column may have held half of another wide character.
#[test]
fn widening_over_a_wide_character_clears_all_of_it() {
    let mut t = term(10, 2, true);
    t.feed("a漢b\x1b[1;1H⚠\u{fe0f}".as_bytes());
    assert_eq!(row(&t, 0), [(0, "⚠\u{fe0f}".into()), (3, "b".into())]);
}

/// Both columns wear the emoji's own colours, whatever the pen is by then.
#[test]
fn the_second_column_is_painted_as_the_first() {
    let mut t = term(10, 2, true);
    t.feed("\x1b[44m⚠\x1b[41m\u{fe0f}\x1b[0m".as_bytes());
    let p = |c| alacritty_terminal::index::Point::new(Line(0), Column(c));
    let g = t.core.term.grid();
    assert_eq!(g[p(0)].bg, g[p(1)].bg);
    assert!(g[p(1)].flags.contains(Flags::WIDE_CHAR_SPACER));
    assert!(g[p(1)].zerowidth().is_none());
}

/// DECRQM says what the mode is; it starts off, and RIS turns it off.
#[test]
fn the_mode_is_reported_and_reset() {
    let mut t = term(10, 2, false);
    let mut asked = |bytes: &[u8]| {
        t.feed(bytes);
        t.feed(b"\x1b[?2027$p");
        t.take_replies().unwrap()
    };
    assert_eq!(asked(b""), "\x1b[?2027;2$y");
    assert_eq!(asked(b"\x1b[?2027h"), "\x1b[?2027;1$y");
    assert_eq!(asked(b"\x1b[?2027l"), "\x1b[?2027;2$y");
    assert_eq!(asked(b"\x1b[?2027h\x1bc"), "\x1b[?2027;2$y");
}

/// The copied text is every character of it, once.
#[test]
fn a_copied_emoji_is_whole() {
    let mut t = term(10, 2, true);
    t.feed(format!("a{FAMILY}b").as_bytes());
    let (text, _) = t.core.line_text(t.core.screen_line(), 0, 10).unwrap();
    assert_eq!(text.trim_end(), format!("a{FAMILY}b"));
}

/// Random lines of emoji, wide characters and letters through a narrower pane
/// and back: every line reads the same at every width.
#[test]
fn emoji_survive_a_reflow() {
    const PARTS: [&str; 7] = [
        "ab",
        "漢",
        "⚠\u{fe0f}",
        "👍🏽",
        FAMILY,
        "1\u{fe0f}\u{20e3}",
        " x",
    ];
    let mut seed = 45u64;
    let mut next = |n: u64| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) % n
    };
    for case in 0..200 {
        let mut text = String::new();
        for _ in 0..next(5) + 1 {
            (0..next(30)).for_each(|_| text += PARTS[next(7) as usize]);
            text += "\r\n";
        }
        text.push('$');
        let cols = 12 + next(40) as u16;
        let mut t = term(cols, 30, true);
        t.feed(text.as_bytes());
        for w in [2 + next(20) as u16, 60, cols] {
            t.resize(GridSize { cols: w, rows: 30 });
            assert_eq!(
                all_text(&t),
                text.replace('\r', ""),
                "case {case}, {cols} to {w}"
            );
        }
    }
}

/// Every line of the buffer, soft-wrapped rows joined, blank ends dropped.
fn all_text(t: &HeadlessTerm) -> String {
    let (mut out, mut abs) = (
        String::new(),
        t.core.screen_line() - t.history_lines() as u64,
    );
    while let Some((line, wrapped)) = t.core.line_text(abs, 0, usize::MAX) {
        out += if wrapped { &line } else { line.trim_end() };
        out += if wrapped { "" } else { "\n" };
        abs += 1;
    }
    out.trim_end().to_string()
}
