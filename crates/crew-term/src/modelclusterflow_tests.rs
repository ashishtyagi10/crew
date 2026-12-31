//! Mode 2027's cells read back as text, and through a change of width.
use super::*;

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

/// A row that ends in a two-column character, the next one still to wrap; and
/// one with no room for a second column: a snapshot gives both back.
#[test]
fn the_end_of_a_row_survives_a_snapshot() {
    for s in [
        "ab漢",
        "ab⚠\u{fe0f}",
        "\x1b[4hab⚠\u{fe0f}",
        "ab👍🏽",
        "\x1b[?7labc⚠\u{fe0f}",
        "\x1b[?7labc☝🏽",
        "\x1b[?7labc❤\u{200d}🔥",
    ] {
        let (mut a, mut b) = (term(4, 3, true), term(4, 3, false));
        a.feed(s.as_bytes());
        b.feed(&a.snapshot(usize::MAX, &[]).bytes);
        for t in [&mut a, &mut b] {
            t.feed(b"z");
        }
        for y in 0..3 {
            assert_eq!(row(&a, y), row(&b, y), "{s:?}, row {y}");
        }
    }
}
