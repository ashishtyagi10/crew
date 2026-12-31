use crate::{GridSize, HeadlessTerm, TermModel, COPY_SPACER};

#[test]
fn a_wide_glyphs_second_column_reads_as_the_spacer_not_a_blank() {
    let mut t = HeadlessTerm::new(GridSize { cols: 8, rows: 3 });
    t.feed("你好a".as_bytes());
    let line = t.core.copy_line(0);
    assert_eq!(&line[..5], ['你', COPY_SPACER, '好', COPY_SPACER, 'a']);
}

/// Ctrl+`v` in copy mode: up-right and down-left came out a column short at
/// each side, as the mouse's block did.
#[test]
fn a_keyboard_block_is_the_same_from_any_corner() {
    let mut t = HeadlessTerm::new(GridSize { cols: 8, rows: 3 });
    t.feed(b"abcde\r\nABCDE");
    for (from, to) in [
        ((0, 1), (1, 3)),
        ((1, 3), (0, 1)),
        ((1, 1), (0, 3)),
        ((0, 3), (1, 1)),
    ] {
        t.core.copy_select(crate::CopySel::Block, from, to);
        assert_eq!(
            t.sel_text().as_deref(),
            Some("bcd\nBCD"),
            "{from:?} to {to:?}"
        );
    }
}
