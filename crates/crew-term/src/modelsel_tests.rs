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
    let kept = {
        print(&mut t, 10..30_000);
        t.history_lines()
    };
    t.sel_update(9, 2);
    let text = t.sel_text().expect("a selection");
    assert_eq!(text.lines().count(), kept + 3);
    assert!(text.ends_with("line 29999"), "ends under the pointer");
}
