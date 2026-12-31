//! Shift+click and the click run in an inbox: each keeps to one card.
use super::tests::*;
use crate::pane::PaneContent;
use crate::pointer::prog::app_tests::app_with;

#[test]
fn an_inbox_keeps_to_the_card_the_first_click_was_in() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mail = crate::gridsel::inbox_tests::pane().content;
    let mut app = app_with(vec![with(mail)], true, 0);
    crate::sysclip::put("untouched".into());
    click(&mut app, "First", 0, PLAIN);
    click(&mut app, "Second", 5, SHIFT);
    let text = copied();
    assert!(
        text.starts_with("First line.") && text.ends_with("Second"),
        "{text:?}"
    );
    assert!(!text.contains('\u{2502}'), "no card's edge: {text:?}");
    // Three clicks take the mail's line, not the row across both cards.
    for _ in 0..3 {
        click(&mut app, "First", 2, PLAIN);
    }
    assert_eq!(copied().trim(), "First line.");
    click(&mut app, "Second", 2, SHIFT);
    assert!(copied().ends_with("Second line."), "{:?}", copied());
    assert!(!copied().contains('\u{2502}'), "{:?}", copied());
    // Held down after the third click, the drag keeps to the card as well.
    app.last_click = None;
    crate::sysclip::put("untouched".into());
    for n in 0..3 {
        point(&mut app, "First", 2);
        press(&mut app, PLAIN);
        if n < 2 {
            release(&mut app);
        }
    }
    point(&mut app, "Second", 2);
    app.selection_drag();
    release(&mut app);
    assert_eq!(copied().trim(), "First line.\n\n Second line.");
    // A press in the card beside it is not one to extend to.
    click(&mut app, "First", 0, PLAIN);
    let PaneContent::Inbox(p) = &app.panes[0].content else {
        unreachable!()
    };
    let grid = app.panes[0].grid;
    let cards = p.cards(grid.cols, grid.rows);
    let (list, mail) = (cards.list.unwrap(), cards.mail.unwrap());
    let at = |b: crate::inbox::cards::Rect| (b.col + 3, b.row + 2);
    assert!(app.grid_mark_holds(0, at(mail)));
    assert!(!app.grid_mark_holds(0, at(list)));
}
