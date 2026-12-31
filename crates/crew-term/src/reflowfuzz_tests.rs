//! Random text through a narrower pane and back (see `reflowroom_tests`).
use super::*;

pub(super) fn dice(mut seed: u64) -> impl FnMut(u64) -> u64 {
    move |n| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) % n
    }
}

/// Any text: nothing is lost or reordered, the cursor stays on its character,
/// and when the blank rows were enough the way back is exact.
#[test]
fn any_text_survives_the_way_there_and_back() {
    let mut next = dice(7);
    let mut exact = 0;
    for case in 0..400 {
        let mut text = "gone\r\n".repeat(next(3) as usize * 9);
        text += if next(2) == 0 { "\x1b[H\x1b[2J" } else { "" };
        for i in 0..next(9) {
            let c = if next(4) == 0 {
                '界'
            } else {
                char::from(b'a' + i as u8)
            };
            text.extend(std::iter::repeat_n(c, next(70) as usize));
            text += "\r\n";
        }
        text += "$ ";
        text.extend(std::iter::repeat_n('t', next(60) as usize));
        text.push('@'); // the cursor's neighbour, wherever it goes
        let (cols, high) = (30 + next(40) as u16, 1 + next(20) as u16);
        let mut t = pane(cols, high, &text);
        let whole = |t: &HeadlessTerm| {
            rows(t, -(t.history_lines() as i32))
                .concat()
                .replace(' ', "")
        };
        let (all, was, at, hist) = (whole(&t), screen(&t), cursor(&t), t.history_lines());
        for w in [2 + next(28) as u16, cols] {
            wide(&mut t, w);
            assert_eq!(whole(&t), all, "case {case} at {w}");
            let g = t.core.term.grid();
            let p = g.cursor.point;
            let near = match (g.cursor.input_needs_wrap, p.column.0) {
                (true, _) => g[p.line][p.column].c,
                (_, 0) => g[p.line - 1i32][Column(g.columns() - 1)].c,
                (_, c) => g[p.line][Column(c - 1)].c,
            };
            assert_eq!(near, '@', "case {case} at {w}: cursor {p:?}");
            // Lines went off the top, or no blank row is left to say that the
            // history is not what fills the screen again: not an exact trip.
            let full = p.line.0 + 1 == i32::from(high);
            if w != cols && (t.history_lines() != hist || (full && hist > 0)) {
                break;
            }
            if w == cols && at.0 + 1 < i32::from(high) {
                assert_eq!(
                    (screen(&t), cursor(&t), t.history_lines()),
                    (was.clone(), at, hist)
                );
                exact += 1;
            }
        }
    }
    assert!(exact > 50, "only {exact} exact round trips");
}

/// The cursor anywhere in the text, on the one `@`, through a run of widths
/// and with text pushed into the history or not: while a blank row is left
/// under the text the cursor stays on it, and no text is ever lost.
#[test]
fn a_cursor_anywhere_stays_on_its_character() {
    let mut next = dice(11);
    let mut held = 0;
    for case in 0..600 {
        let (cols, high) = (5 + next(40) as u16, 2 + next(14) as u16);
        let lines = 1 + next(6);
        let (mark, mut text) = (next(lines), String::new());
        for i in 0..lines {
            text.extend(std::iter::repeat_n('x', next(50) as usize));
            text += if i == mark { "@" } else { "" };
            text.extend(std::iter::repeat_n('y', next(50) as usize));
            text += "\r\n";
        }
        // Up to five line feeds on the last row: blank rows, and a history.
        text += &format!("\x1b[{high};1H{}", "\n".repeat(next(6) as usize));
        let mut t = pane(cols, high, &text);
        let all = |t: &HeadlessTerm| rows(t, -(t.history_lines() as i32)).concat();
        let Some(y) = screen(&t).iter().position(|r| r.contains('@')) else {
            continue;
        };
        let x = screen(&t)[y].find('@').unwrap();
        t.feed(format!("\x1b[{};{}H", y + 1, x + 1).as_bytes());
        let before = all(&t);
        for _ in 0..4 {
            // Not carried along yet, with room or without: a cursor whose row
            // already goes on in the next one, when it lands past the new width.
            let (w, now) = (2 + next(60) as usize, t.core.term.grid().columns());
            if w < now && t.wrapped_rows()[cursor(&t).0 as usize] {
                break;
            }
            wide(&mut t, w as u16);
            assert_eq!(all(&t), before, "case {case}: text lost");
            if screen(&t).len() == usize::from(high) {
                break; // full: anchored at the bottom, the cursor may be off
            }
            let (row, col) = cursor(&t);
            let under = rows(&t, row)[0].chars().nth(col);
            assert_eq!(under, Some('@'), "case {case}");
            held += 1;
        }
    }
    assert!(held > 200, "only {held} steps with room");
}
