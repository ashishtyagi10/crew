use super::End;
use crate::chatmsgs::tests::msg;

#[test]
fn an_end_on_a_header_outlives_its_clock() {
    let _g = crate::app::theme_test_guard();
    let mut p = crate::chat::tests::pane();
    let mut m = msg("coder", "north");
    m.ts = "1000".into();
    p.push_capped(m);
    let end = p.laid_lines(60, 200_000, |l, lines| End::at(l, lines, 0, 40));
    let end = end.unwrap();
    let words = |lines: &[crate::chatbody::CardLine]| lines[0].iter().map(|c| c.c).collect();
    let said = |now| p.laid_lines(60, now, |_, lines| -> String { words(lines) });
    assert_ne!(said(200_000), said(900_000), "the header says how long ago");
    let now = p.laid_lines(60, 900_000, |l, lines| end.spot(l, lines, false));
    assert_eq!(now, Some((0, 40)));
}
