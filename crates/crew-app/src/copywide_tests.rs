use super::*;
use crew_term::COPY_SPACER as S;

/// One row: "你好 ab" with each wide glyph's second column a spacer.
struct Row;

impl Text for Row {
    fn span(&self) -> (i64, i64) {
        (0, 0)
    }
    fn line(&self, _: i64) -> Vec<char> {
        ['你', S, '好', S, ' ', 'a', 'b', ' '].into()
    }
}

fn go(from: u16, m: Motion) -> u16 {
    let view = View { top: 0, rows: 3 };
    step(&Row, view, Caret { line: 0, col: from }, m).col
}

#[test]
fn two_wide_glyphs_in_a_row_are_one_word() {
    assert_eq!(go(0, Motion::WordNext), 5, "w from 你 skips 好 too");
    assert_eq!(go(5, Motion::WordBack), 0, "b lands on the first glyph");
    assert_eq!(
        go(0, Motion::WordEnd),
        2,
        "e ends on 好, the word's last glyph"
    );
    assert_eq!(go(2, Motion::WordEnd), 6, "and then on b");
    assert_eq!(go(5, Motion::LineFirstInk), 0);
}

#[test]
fn l_and_h_step_over_the_spacer_column() {
    assert_eq!(go(0, Motion::Right), 2);
    assert_eq!(go(2, Motion::Left), 0);
    assert_eq!(go(2, Motion::Right), 4, "onto the blank after 好");
}

#[test]
fn a_vertical_move_never_rests_on_a_spacer() {
    assert_eq!(go(1, Motion::Down), 0);
    assert_eq!(go(3, Motion::Up), 2);
}
