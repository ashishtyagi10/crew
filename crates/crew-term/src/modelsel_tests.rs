//! A selection whose text moves while the button is still down.
use crate::{GridSize, HeadlessTerm, TermModel};

fn numbered(rows: u16, lines: std::ops::Range<u32>) -> HeadlessTerm {
    let mut t = HeadlessTerm::new(GridSize { cols: 20, rows });
    print(&mut t, lines);
    t
}

fn print(t: &mut HeadlessTerm, lines: std::ops::Range<u32>) {
    for n in lines {
        t.feed(format!("line {n:05}\r\n").as_bytes());
    }
}

/// The anchor used to stay on its grid line while output moved the text up,
/// so each line printed mid-drag dropped one from the selection's start.
#[test]
fn output_during_a_drag_leaves_the_start_on_its_text() {
    let mut t = numbered(8, 0..20); // rows 0–6 show 13–19, row 7 the cursor
    t.sel_start(0, 2, false); // line 15
    t.sel_update(9, 4); // line 17
    assert_eq!(
        t.sel_text().as_deref(),
        Some("line 00015\nline 00016\nline 00017")
    );
    print(&mut t, 20..22);
    t.sel_update(9, 4); // now line 19
    assert_eq!(
        t.sel_text().as_deref(),
        Some("line 00015\nline 00016\nline 00017\nline 00018\nline 00019")
    );
}

/// Backwards the anchor is the END, and moves with its text all the same.
#[test]
fn output_during_a_backward_drag_leaves_the_end_on_its_text() {
    let mut t = numbered(8, 0..20);
    t.sel_start(9, 5, false); // line 18
    t.sel_update(0, 4);
    print(&mut t, 20..23);
    t.sel_update(0, 1); // line 17
    assert_eq!(t.sel_text().as_deref(), Some("line 00017\nline 00018"));
}

/// Text pushed out of a full scrollback cannot be selected; the drag then
/// starts at the oldest line kept rather than past the buffer's top.
#[test]
fn an_anchor_thrown_away_holds_to_the_oldest_line() {
    let mut t = numbered(4, 0..10);
    t.sel_start(0, 0, false);
    t.sel_update(9, 1);
    let kept = {
        print(&mut t, 10..30_000);
        t.history_lines()
    };
    t.sel_update(9, 2);
    let text = t.sel_text().expect("a selection");
    assert_eq!(text.lines().count(), kept + 3);
    assert!(text.ends_with("line 29999"), "ends under the pointer");
}

/// Leaving a full-screen program mid-drag is not output: the primary screen's
/// whole history must not land in the selection.
#[test]
fn a_program_leaving_the_alternate_screen_adds_no_history() {
    let mut t = numbered(8, 0..500);
    t.feed(b"\x1b[?1049h\x1b[Hone\r\ntwo\r\nthree");
    t.sel_start(0, 1, false);
    t.sel_update(3, 2);
    t.feed(b"\x1b[?1049l");
    t.sel_update(9, 3);
    assert!(t.sel_text().unwrap_or_default().lines().count() <= 8);
}

/// A taller window pulls lines back out of the history: the text moves DOWN.
#[test]
fn a_window_growing_mid_drag_leaves_the_start_on_its_text() {
    let mut t = numbered(8, 0..20);
    t.sel_start(0, 2, false); // line 15
    t.sel_update(9, 4);
    t.resize(GridSize { cols: 20, rows: 11 });
    t.sel_update(9, 8); // line 18
    let text = t.sel_text().expect("a selection");
    assert!(text.starts_with("line 00015"), "{text:?}");
    assert!(text.ends_with("line 00018"), "{text:?}");
}

/// Lines scrolling through a region above a fixed row do not move that row.
#[test]
fn an_anchor_below_a_scroll_region_stays_put() {
    let mut t = numbered(8, 0..0);
    t.feed(b"\x1b[7;1Hstatus one\x1b[8;1Hstatus two\x1b[1;6r\x1b[6;1H");
    t.sel_start(0, 6, false);
    t.sel_update(5, 7);
    t.feed(b"\r\na\r\nb\r\nc");
    t.sel_update(9, 7);
    assert_eq!(t.sel_text().as_deref(), Some("status one\nstatus two"));
}

/// Only the far end has left the scrollback: the anchor is still there, and
/// moved by its own end's lines, not by those of the one that was cut short.
#[test]
fn a_far_end_thrown_away_does_not_move_the_anchor() {
    let mut t = numbered(4, 0..10);
    t.sel_start(9, 2, false); // the last letter of line 9
    t.sel_update(0, 0); // line 7
    print(&mut t, 10..10_011); // the oldest line kept is 8
    t.sel_update(0, 0);
    let text = t.sel_text().expect("a selection");
    assert!(text.starts_with("9\nline 00010\n"), "{:?}", &text[..24]);
}

/// A block is the same rectangle whichever corner the press was on. Which end
/// loses its last cell goes by COLUMN in a block, not by reading order: up and
/// to the right, and down and to the left, it came out a column short at each
/// side, and two columns came out as nothing.
#[test]
fn a_block_takes_the_same_columns_from_any_corner() {
    let corners = [
        ("down right", (1, 0), (3, 2)),
        ("up left", (3, 2), (1, 0)),
        ("up right", (1, 2), (3, 0)),
        ("down left", (3, 0), (1, 2)),
    ];
    for (name, from, to) in corners {
        let mut t = HeadlessTerm::new(GridSize { cols: 10, rows: 4 });
        t.feed(b"abcde\r\nABCDE\r\nvwxyz");
        t.sel_start(from.0, from.1, true);
        t.sel_update(to.0, to.1);
        assert_eq!(t.sel_text().as_deref(), Some("bcd\nBCD\nwxy"), "{name}");
        // What is lit is what is copied.
        let bg = crate::model::modelcells::selection_bg();
        let lit = |c: &&crate::RenderCell| c.bg == bg;
        let cells = t.cells(false);
        let mut lit: Vec<(u16, u16)> = cells.iter().filter(lit).map(|c| (c.row, c.col)).collect();
        lit.sort_unstable();
        let want: Vec<_> = (0..3).flat_map(|r| (1..4).map(move |c| (r, c))).collect();
        assert_eq!(lit, want, "{name}");
    }
}

/// One column wide, straight up or straight down, and two columns wide on the
/// diagonal: none of them is empty.
#[test]
fn a_narrow_block_is_never_empty() {
    let narrow = [
        ("up", (2, 1), (2, 0), "c\nC"),
        ("down", (2, 0), (2, 1), "c\nC"),
        ("up, one right", (2, 1), (3, 0), "cd\nCD"),
        ("down, one left", (3, 0), (2, 1), "cd\nCD"),
    ];
    for (name, from, to, want) in narrow {
        let mut t = HeadlessTerm::new(GridSize { cols: 10, rows: 3 });
        t.feed(b"abcde\r\nABCDE");
        t.sel_start(from.0, from.1, true);
        t.sel_update(to.0, to.1);
        assert_eq!(t.sel_text().as_deref(), Some(want), "{name}");
    }
}
