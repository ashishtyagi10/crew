use super::*;
use crate::gridsel::selection_text;

/// Row 0: `alpha` 0–4, `beta` 6–9, `gamma` 11–15. Row 1: `second line here`.
/// Row 2 is blank. Spaces are drawn cells, as a pane's are.
fn grid() -> Vec<CellView> {
    let rows = ["alpha beta gamma", "second line here", "", "  last"];
    let mut v = Vec::new();
    for (r, text) in rows.iter().enumerate() {
        for (c, ch) in text.chars().enumerate() {
            v.push(CellView {
                col: c as u16,
                row: r as u16,
                c: ch,
                ..Default::default()
            });
        }
    }
    v
}

fn text(origin: (u16, u16), at: (u16, u16), line: bool) -> Option<String> {
    let g = grid();
    widen(&g, 0, origin, at, line).map(|s| selection_text(&g, &s))
}

#[test]
fn forward_the_far_end_snaps_to_the_end_of_its_word() {
    // Double click on `beta`, pointer into `gamma`'s second letter.
    assert_eq!(text((7, 0), (12, 0), false).as_deref(), Some("beta gamma"));
}

#[test]
fn backwards_the_far_end_snaps_to_the_start_of_its_word() {
    // The anchor moves to the word's END, so `beta` stays whole.
    assert_eq!(text((7, 0), (3, 0), false).as_deref(), Some("alpha beta"));
}

#[test]
fn inside_the_word_it_is_just_the_word() {
    assert_eq!(text((7, 0), (9, 0), false).as_deref(), Some("beta"));
    assert_eq!(text((7, 0), (6, 0), false).as_deref(), Some("beta"));
}

#[test]
fn across_rows_words_snap_on_both_ends() {
    assert_eq!(
        text((7, 0), (8, 1), false).as_deref(),
        Some("beta gamma\nsecond line")
    );
    assert_eq!(
        text((8, 1), (1, 0), false).as_deref(),
        Some("alpha beta gamma\nsecond line")
    );
}

#[test]
fn a_separator_under_the_pointer_takes_just_that_cell() {
    assert_eq!(text((7, 0), (10, 0), false).as_deref(), Some("beta"));
}

#[test]
fn a_triple_click_drag_takes_whole_lines_either_way() {
    assert_eq!(
        text((3, 0), (2, 1), true).as_deref(),
        Some("alpha beta gamma\nsecond line here")
    );
    assert_eq!(
        text((3, 3), (9, 1), true).as_deref(),
        Some("second line here\n\n  last"),
        "the triple click keeps the indent, as its own line does"
    );
}

#[test]
fn a_blank_origin_selects_nothing() {
    assert_eq!(text((5, 0), (12, 0), false), None, "on a space");
    assert_eq!(text((0, 2), (3, 0), true), None, "on a blank row");
}

#[test]
fn the_anchor_stays_inside_the_origin_word() {
    // An inbox keeps to the card the anchor is in, so it must not wander.
    let g = grid();
    for at in [(0, 0), (15, 0), (3, 1)] {
        let s = widen(&g, 0, (7, 0), at, false).unwrap();
        assert!((6..=9).contains(&s.anchor.0) && s.anchor.1 == 0, "{at:?}");
    }
}
