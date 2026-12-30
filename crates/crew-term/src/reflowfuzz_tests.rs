//! Random text through a narrower pane and back (see `reflowroom_tests`).
use super::*;

/// Any text: nothing is lost or reordered, the cursor stays on its character,
/// and when the blank rows were enough the way back is exact.
#[test]
fn any_text_survives_the_way_there_and_back() {
    let mut seed = 7u64;
    let mut next = |n: u64| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) % n
    };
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
