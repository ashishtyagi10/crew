//! A scrolled-back view through a change of width (see `reflowroom_tests`).
use super::*;

/// Thirty lines of history, `pad` cells long, over [`LS`] on `high` rows.
fn scrolled(high: u16, pad: usize, back: i32) -> HeadlessTerm {
    let old: String = (10..40)
        .map(|i| format!("old{i}{}\r\n", "-".repeat(pad)))
        .collect();
    let mut t = pane(40, high, &format!("{old}\x1b[H\x1b[2J{LS}"));
    t.scroll(back);
    t
}

/// Row `row` of the view.
fn at(t: &HeadlessTerm, row: i32) -> String {
    rows(t, row - t.display_offset() as i32)[0].clone()
}

/// The first line stays the first, there and back: with a view that ends in the
/// blank rows, in the text and in the history, over lines that wrap or do not.
#[test]
fn a_scrolled_back_view_keeps_its_first_line() {
    for pad in [0, 10] {
        for back in [1, 3, 9, 16] {
            let mut t = scrolled(12, pad, back);
            let first = format!("old{}", 40 - back);
            for cols in [40, 10, 25, 40] {
                wide(&mut t, cols);
                assert!(
                    at(&t, 0).starts_with(&first),
                    "{back}, {cols}: {}",
                    at(&t, 0)
                );
            }
            assert_eq!(t.display_offset(), back as usize);
        }
    }
}

/// With seven rows some lines of the screen go up into the view as well.
#[test]
fn lines_that_leave_the_screen_join_the_view() {
    let mut t = scrolled(7, 10, 1);
    wide(&mut t, 10);
    assert!(at(&t, 0).starts_with("old39"), "{}", at(&t, 0));
    assert_eq!(t.display_offset(), 4);
}

/// The live screen stays the live screen, whatever wraps.
#[test]
fn the_live_screen_stays_live() {
    for high in [7, 12] {
        let mut t = scrolled(high, 10, 0);
        for cols in [10, 40] {
            wide(&mut t, cols);
            assert_eq!(t.display_offset(), 0);
        }
    }
}

/// The view's first line comes down onto the screen with the rest of it.
#[test]
fn a_view_whose_line_joins_the_screen_follows_it() {
    let text = "old\r\nold\r\naaaaaaaaaabbbbbbbbbbccccc\r\nddd\x1b[6;1H\n\n\n\x1b[3;3H";
    let mut t = pane(10, 6, text);
    t.scroll(1);
    assert_eq!(at(&t, 0), "aaaaaaaaaa");
    wide(&mut t, 40);
    assert_eq!(at(&t, 0), "aaaaaaaaaabbbbbbbbbbccccc");
    assert_eq!(t.display_offset(), 0);
}

/// No blank rows: the reflow's own rule, which holds the view's last line.
#[test]
fn a_view_over_a_full_screen_keeps_its_last_line() {
    let mut t = scrolled(5, 0, 9);
    for cols in [40, 10, 40] {
        wide(&mut t, cols);
        assert_eq!(at(&t, 4), "old35", "{cols} columns");
    }
}
