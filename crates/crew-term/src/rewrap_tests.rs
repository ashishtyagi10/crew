//! Every place in a buffer, followed through random widths and heights.
use super::*;
use crate::{GridSize, HeadlessTerm, TermModel};
use alacritty_terminal::index::{Column, Line};
use std::collections::HashMap;

fn dice(mut seed: u64) -> impl FnMut(u64) -> u64 {
    move |n| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) % n
    }
}

/// A token: a character that is in the text once. Every third is two columns.
fn token(n: u32) -> char {
    let from = if n.is_multiple_of(3) { 0x4e00 } else { 0xe000 };
    char::from_u32(from + n).unwrap()
}

/// Where every token of the shell's screen and history is, in absolute lines.
fn tokens(t: &HeadlessTerm) -> HashMap<char, (u64, u16)> {
    let g = t.core.shell_grid();
    let top = t.core.evicted + g.history_size() as u64;
    let mut at = HashMap::new();
    for l in -(g.history_size() as i32)..g.screen_lines() as i32 {
        for c in 0..g.columns() {
            let ch = g[Line(l)][Column(c)].c;
            if ('\u{4e00}'..='\u{f8ff}').contains(&ch) {
                at.insert(ch, ((top as i64 + i64::from(l)) as u64, c as u16));
            }
        }
    }
    at
}

/// Lines of filler, blanks, painted blanks and tokens, some with the cursor
/// put back up into them, then a full-screen program now and then.
fn text(next: &mut impl FnMut(u64) -> u64, rows: u16) -> String {
    let (mut out, mut n) = (String::new(), 0);
    for _ in 0..next(40) {
        for _ in 0..next(5) {
            match next(4) {
                0 => out += &" ".repeat(next(30) as usize),
                1 => out += &format!("\x1b[44m{}\x1b[m", " ".repeat(next(9) as usize)),
                _ => out += &"x".repeat(next(40) as usize),
            }
            out.push(token(n));
            n += 1;
        }
        out += "\r\n";
    }
    if next(3) == 0 {
        out += &format!("\x1b[{};{}H", 1 + next(rows.into()), 1 + next(9));
    }
    if next(4) == 0 {
        out += "\x1b[?1049hfull screen";
    }
    out
}

#[test]
fn every_place_is_followed_through_any_resize() {
    let mut next = dice(49);
    let (mut kept, mut cut, mut evicted, mut alt) = (0, 0, 0, 0);
    for case in 0..1500 {
        let size = |next: &mut dyn FnMut(u64) -> u64| GridSize {
            cols: 2 + next(70) as u16,
            rows: 1 + next(20) as u16,
        };
        let first = size(&mut next);
        let mut t = HeadlessTerm::new(first);
        t.set_scrollback([5, 40, 10_000][next(3) as usize]);
        t.feed(text(&mut next, first.rows).as_bytes());
        for step in 0..3 {
            let (was, old) = (tokens(&t), t.core.term.columns());
            let to = size(&mut next);
            t.resize(to);
            let Some(map) = t.take_rewrap() else {
                assert_eq!(old, usize::from(to.cols), "case {case}: no map");
                assert_eq!(was, tokens(&t), "case {case}: no map, and lines moved");
                continue;
            };
            let now = tokens(&t);
            alt += usize::from(t.core.alt());
            for (c, (line, col)) in was {
                let to = map.at(line, col);
                let why = format!("case {case}.{step}: {c:?} was {line},{col}, said {to:?}");
                match (now.get(&c), to) {
                    (Some(at), Some(to)) => {
                        assert_eq!(*at, to, "{why}");
                        kept += 1;
                    }
                    (None, None) => cut += 1,
                    (None, Some((l, _))) => {
                        assert!(l < t.core.evicted, "{why}, and it is nowhere");
                        evicted += 1;
                    }
                    (Some(at), None) => panic!("{why}, and it is at {at:?}"),
                }
            }
        }
        // Back from the full-screen program the lines keep their numbers.
        let was = tokens(&t);
        if t.core.alt() {
            t.feed(b"\x1b[?1049l");
            for (c, at) in tokens(&t) {
                assert_eq!(was[&c], at, "case {case}: {c:?} after the program");
            }
            assert!(t.history_lines() <= t.core.history_cap);
        }
    }
    let seen = [kept, cut, evicted, alt];
    assert!(seen.iter().all(|&n| n > 100), "too few of a kind: {seen:?}");
}

#[test]
fn a_place_with_no_text_keeps_its_column_for_the_way_back() {
    let mut t = HeadlessTerm::new(GridSize { cols: 80, rows: 9 });
    t.feed(b"ab\r\n");
    t.resize(GridSize { cols: 20, rows: 9 });
    assert_eq!(t.take_rewrap().unwrap().at(0, 50), Some((0, 50)));
    assert!(t.take_rewrap().is_none(), "taken once");
    t.resize(GridSize { cols: 20, rows: 12 });
    assert!(t.take_rewrap().is_none(), "rows gained move nothing");
    t.resize(GridSize { cols: 20, rows: 3 });
    let map = t.take_rewrap().unwrap();
    assert_eq!((map.at(1, 0), map.at(5, 0)), (Some((1, 0)), None), "cut");
}

/// The end of a range is one past its last line, wherever that is.
#[test]
fn a_range_keeps_its_rows() {
    let mut t = HeadlessTerm::new(GridSize { cols: 40, rows: 9 });
    let x = "x".repeat(40);
    t.feed(format!("a\r\n{x}\r\n{x}yy\r\nb").as_bytes());
    t.resize(GridSize { cols: 20, rows: 9 });
    let map = t.take_rewrap().unwrap();
    let ends: Vec<_> = (0..=5).map(|l| (map.line(l), map.end(l))).collect();
    // a / xx / xx+yy / b: rows 0, 1-2, 3-5, 6. Old row 3 is the `yy`, old 4 the `b`.
    assert_eq!(ends, [(0, 0), (1, 1), (3, 3), (5, 5), (6, 6), (7, 7)]);
    t.resize(GridSize { cols: 80, rows: 9 });
    let map = t.take_rewrap().unwrap();
    // `yy` is in the row the x's are on: it starts there and ends after it.
    assert_eq!((map.line(5), map.end(5)), (2, 3));
}
