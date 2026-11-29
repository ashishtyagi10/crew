use crate::{GridSize, HeadlessTerm, TermModel, COPY_SPACER};

#[test]
fn a_wide_glyphs_second_column_reads_as_the_spacer_not_a_blank() {
    let mut t = HeadlessTerm::new(GridSize { cols: 8, rows: 3 });
    t.feed("你好a".as_bytes());
    let line = t.core.copy_line(0);
    assert_eq!(&line[..5], ['你', COPY_SPACER, '好', COPY_SPACER, 'a']);
}
