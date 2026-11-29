use super::*;

/// A buffer of rows padded to the same width, numbered from `FIRST` so a
/// test cannot pass by treating the line number as an index.
struct Grid(Vec<String>);

const FIRST: i64 = 100;
const W: usize = 12;

fn grid(rows: &[&str]) -> Grid {
    Grid(rows.iter().map(|r| format!("{r:<W$}")).collect())
}

impl Text for Grid {
    fn span(&self) -> (i64, i64) {
        (FIRST, FIRST + self.0.len() as i64 - 1)
    }
    fn line(&self, at: i64) -> Vec<char> {
        usize::try_from(at - FIRST)
            .ok()
            .and_then(|i| self.0.get(i))
            .map_or_else(Vec::new, |r| r.chars().collect())
    }
}

fn at(row: i64, col: u16) -> Caret {
    Caret {
        line: FIRST + row,
        col,
    }
}

fn go(g: &Grid, from: Caret, m: Motion) -> Caret {
    let view = View {
        top: FIRST + 2,
        rows: 5,
    };
    step(g, view, from, m)
}

/// Every key of a sequence applied in turn.
fn walk(g: &Grid, mut c: Caret, keys: &[Motion]) -> Vec<Caret> {
    keys.iter()
        .map(|m| {
            c = go(g, c, *m);
            c
        })
        .collect()
}

#[test]
fn w_visits_each_word_and_each_punctuation_run() {
    let g = grid(&["foo.bar baz", "  qux"]);
    let got = walk(&g, at(0, 0), &[Motion::WordNext; 5]);
    assert_eq!(
        got,
        [at(0, 3), at(0, 4), at(0, 8), at(1, 2), at(1, 2)],
        "foo . bar baz | qux, then the end holds"
    );
}

#[test]
fn e_lands_on_the_last_cell_of_each_word() {
    let g = grid(&["foo.bar baz", "  qux"]);
    let got = walk(&g, at(0, 0), &[Motion::WordEnd; 5]);
    assert_eq!(got, [at(0, 2), at(0, 3), at(0, 6), at(0, 10), at(1, 4)]);
}

#[test]
fn b_walks_back_to_each_word_start_across_lines() {
    let g = grid(&["foo.bar baz", "  qux"]);
    let got = walk(&g, at(1, 4), &[Motion::WordBack; 6]);
    assert_eq!(
        got,
        [at(1, 2), at(0, 8), at(0, 4), at(0, 3), at(0, 0), at(0, 0)],
        "qux, baz, bar, '.', foo, then the top holds"
    );
}

#[test]
fn a_word_does_not_join_a_line_end_to_the_next_line_start() {
    let g = grid(&["abcdefghijkl", "mno"]);
    assert_eq!(go(&g, at(0, 0), Motion::WordNext), at(1, 0));
}

#[test]
fn zero_caret_dollar_stay_on_their_line() {
    let g = grid(&["  foo bar   ", "", "x"]);
    assert_eq!(go(&g, at(0, 5), Motion::LineStart), at(0, 0));
    assert_eq!(go(&g, at(0, 5), Motion::LineFirstInk), at(0, 2));
    assert_eq!(go(&g, at(0, 0), Motion::LineEnd), at(0, 8), "last glyph");
    assert_eq!(go(&g, at(1, 7), Motion::LineEnd), at(1, 0), "blank line");
    assert_eq!(go(&g, at(1, 7), Motion::LineFirstInk), at(1, 0));
}

#[test]
fn g_and_capital_g_go_to_the_ends_of_the_whole_buffer() {
    let g = grid(&["a", "b", "c", "d", "e", "f", "g", "h"]);
    assert_eq!(go(&g, at(3, 4), Motion::Top), at(0, 0));
    assert_eq!(go(&g, at(3, 4), Motion::Bottom), at(7, 0));
}

#[test]
fn the_edges_clamp_instead_of_leaving_the_buffer() {
    let g = grid(&["a", "b"]);
    assert_eq!(go(&g, at(0, 0), Motion::Up), at(0, 0));
    assert_eq!(go(&g, at(0, 0), Motion::Left), at(0, 0));
    assert_eq!(go(&g, at(1, 0), Motion::Down), at(1, 0));
    let right = go(&g, at(1, W as u16 - 1), Motion::Right);
    assert_eq!(right, at(1, W as u16 - 1), "the last column holds");
    assert_eq!(go(&g, at(0, 3), Motion::Down), at(1, 3), "column kept");
}

#[test]
fn half_pages_move_half_the_rows_and_clamp() {
    let g = grid(&["a"; 10]);
    assert_eq!(go(&g, at(5, 0), Motion::HalfDown), at(7, 0), "5 rows -> 2");
    assert_eq!(go(&g, at(5, 0), Motion::HalfUp), at(3, 0));
    assert_eq!(go(&g, at(9, 0), Motion::HalfDown), at(9, 0));
    assert_eq!(go(&g, at(1, 0), Motion::HalfUp), at(0, 0));
}

#[test]
fn h_m_l_are_the_screens_top_middle_and_bottom() {
    let g = grid(&["a"; 10]);
    // The view is rows 2..=6.
    assert_eq!(go(&g, at(9, 3), Motion::ScreenTop), at(2, 3));
    assert_eq!(go(&g, at(9, 3), Motion::ScreenMid), at(4, 3));
    assert_eq!(go(&g, at(0, 3), Motion::ScreenBottom), at(6, 3));
}

#[test]
fn a_one_line_buffer_still_answers() {
    let g = grid(&["x"]);
    for m in [
        Motion::WordNext,
        Motion::WordBack,
        Motion::WordEnd,
        Motion::Down,
    ] {
        let c = go(&g, at(0, 0), m);
        assert_eq!(c.line, FIRST, "{m:?}");
    }
}
