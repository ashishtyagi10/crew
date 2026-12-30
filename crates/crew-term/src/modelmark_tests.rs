//! The mark a press leaves, and the Shift+click that extends from it.
use crate::{GridSize, HeadlessTerm, TermModel};

/// Rows 0–6 show lines 13–19, row 7 the cursor.
fn numbered() -> HeadlessTerm {
    let mut t = HeadlessTerm::new(GridSize { cols: 20, rows: 8 });
    print(&mut t, 0..20);
    t
}

fn print(t: &mut HeadlessTerm, lines: std::ops::Range<u32>) {
    for n in lines {
        t.feed(format!("line {n:05}\r\n").as_bytes());
    }
}

/// It has no range for the renderer to ask, so its own line has to be found.
#[test]
fn a_mark_moves_with_the_output_under_it() {
    let mut t = numbered();
    t.sel_start(5, 4, false); // line 17
    assert!(t.sel_held());
    assert_eq!(t.sel_text(), None);
    print(&mut t, 20..23);
    assert!(t.sel_extend(9, 3)); // now line 19
    assert_eq!(
        t.sel_text().as_deref(),
        Some("00017\nline 00018\nline 00019")
    );
}

/// The start of a drag was read from the screen at the first move, so a line
/// printed between the press and that move put it a line too low.
#[test]
fn output_before_the_first_move_leaves_the_start_on_its_text() {
    let mut t = numbered();
    t.sel_start(0, 4, false);
    print(&mut t, 20..21);
    t.sel_update(9, 4); // line 18
    assert_eq!(t.sel_text().as_deref(), Some("line 00017\nline 00018"));
}

#[test]
fn a_selection_that_is_gone_is_not_extended() {
    let mut t = numbered();
    assert!(!t.sel_extend(9, 3));
    t.sel_start(0, 4, false);
    t.sel_update(9, 4);
    t.feed(b"\x1b[5;1H\x1b[2K");
    assert!(!t.sel_held());
    assert!(!t.sel_extend(9, 5));
    assert_eq!(t.sel_text(), None);
}

/// A block dragged up and one column right is empty to alacritty: it must
/// not be read as a mark, or the anchor is lost for the rest of the drag.
#[test]
fn a_block_that_passes_through_nothing_keeps_its_anchor() {
    let mut t = numbered();
    t.sel_start(5, 4, true);
    t.sel_update(6, 3);
    t.sel_update(2, 3);
    assert_eq!(t.sel_text().as_deref(), Some("ne 0\nne 0"));
    t.sel_start(5, 4, true);
    assert!(t.sel_extend(9, 5));
    assert_eq!(t.sel_text().as_deref(), Some("00017\n00018"));
}

/// The bottom-right cell is as good a mark as any.
#[test]
fn a_mark_on_the_last_cell_extends_backwards() {
    let mut t = numbered();
    t.sel_start(19, 7, false);
    print(&mut t, 20..21);
    assert!(t.sel_extend(5, 6)); // line 20, its mark now a row up
    assert_eq!(t.sel_text().as_deref(), Some("00020"));
}

/// Its text is past the end of a full scrollback: extending from the oldest
/// line kept would copy the whole history.
#[test]
fn a_mark_whose_line_was_thrown_away_is_none() {
    for drag in [false, true] {
        let mut t = numbered();
        t.sel_start(0, 4, false);
        if drag {
            t.sel_update(9, 4);
        }
        print(&mut t, 20..10_100);
        assert!(!t.sel_held(), "dragged: {drag}");
        assert!(!t.sel_extend(9, 3));
    }
}

/// Dragged up and one column right, a block is empty and runs backwards.
#[test]
fn an_empty_backward_block_moves_with_its_text() {
    let mut t = numbered();
    t.sel_start(5, 4, true); // line 17
    t.sel_update(6, 3);
    assert_eq!(t.sel_text(), None);
    print(&mut t, 20..21);
    t.sel_update(9, 4); // line 18
    assert_eq!(t.sel_text().as_deref(), Some("00017\n00018"));
}
