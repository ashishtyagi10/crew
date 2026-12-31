//! A drag at the edges of what is drawn: a line break, a wrapped row's end,
//! the last row in view.
use super::tests::{cell, doc, drag, right, rows};
use crate::gridmark::Grain;

/// A line break inside a paragraph is drawn as a space no byte stands for:
/// a drag to it ends after the word before it.
#[test]
fn a_drag_to_a_soft_break_takes_the_whole_word() {
    let mut p = doc("intro\n\none\ntwo\n");
    let at = cell(&p, "one two");
    assert_eq!(drag(&mut p, at, right(at, 3)), "one");
}

/// The end of a wrapped row and the start of the next are one byte: a pointer
/// held there must not walk the view down a row for each cell it slips.
#[test]
fn a_drag_along_a_wrapped_rows_end_scrolls_nothing() {
    let mut p = doc(&"abcdefghij".repeat(40));
    p.scroll = 1;
    p.mouse_press((1, 3), false, 20);
    for col in [18, 19, 18, 19] {
        p.mouse_drag((1, col), Grain::Cell, 20);
    }
    let row = rows(&p, 20)[2].clone();
    let got = p.selected_text().unwrap();
    assert_eq!(got, row[3..], "to the row's last character");
    p.mouse_press((1, 19), false, 20);
    p.mouse_settle(20, 20);
    assert_eq!(p.scroll, 1);
}

/// The last row used to scroll up a row under the press, so a drag along it
/// began on one line and ended on the next.
#[test]
fn a_press_on_the_last_row_in_view_leaves_the_view_where_it_is() {
    let lines: Vec<String> = (0..60).map(|n| format!("- item {n:02}")).collect();
    let mut p = doc(&lines.join("\n"));
    let at = cell(&p, "item 19");
    assert_eq!(drag(&mut p, at, right(at, 4)), "item");
    assert_eq!(p.scroll, 0);
}

/// A table's rules are the renderer's: a drag past a cell's last letter ends
/// there, and a click beside it types into that cell, not the next one.
#[test]
fn a_drag_over_a_table_cell_leaves_the_pipe_alone() {
    let table = "intro\n\n| fruit | n |\n|---|---|\n| apple | b |\n";
    for n in [5, 6] {
        let mut p = doc(table);
        let at = cell(&p, "apple");
        assert_eq!(drag(&mut p, at, right(at, n)), "apple");
        let mut p = doc(table);
        assert_eq!(drag(&mut p, right(at, n), at), "apple", "and back");
    }
    // As far as the next cell's first letter, which it stops before.
    let mut p = doc(table);
    let (from, to) = (cell(&p, "apple"), cell(&p, "b"));
    assert_eq!(drag(&mut p, from, to), "apple");
    let mut p = doc(table);
    let at = cell(&p, "apple");
    drag(&mut p, right(at, 6), right(at, 6));
    p.insert("s", 60, 20);
    assert!(p.source_str().unwrap().contains("| apples | b |"));
}

/// The heading you are under is drawn over the top row, and a caret there is
/// under it: let go, the view gives it a row.
#[test]
fn a_click_on_the_top_row_comes_out_from_under_the_heading() {
    let lines: Vec<String> = (0..60).map(|n| format!("- item {n:02}")).collect();
    let mut p = doc(&format!("# Head\n\n{}", lines.join("\n")));
    p.scroll = 10;
    p.mouse_press((0, 4), false, 60);
    assert_eq!(p.scroll, 10, "not under the button");
    p.mouse_settle(60, 20);
    assert_eq!(p.scroll, 9);
    // Asked for from the keyboard (`i`), it starts there too.
    p.stop_editing();
    p.scroll = 10;
    p.edit_here(60, 20);
    assert_eq!(p.scroll, 9);
}

/// End on a wrapped row is the next row's first byte; that is no shift of the
/// layout, and the view stays.
#[test]
fn a_key_to_a_wrapped_rows_end_scrolls_nothing() {
    let mut p = doc(&"abcdefghij".repeat(40));
    p.mouse_press((8, 3), false, 20);
    p.mouse_settle(20, 20);
    for _ in 0..3 {
        p.move_caret(crate::viewpane::caret::Step::End, 20, 20);
    }
    assert_eq!(p.scroll, 0);
}
