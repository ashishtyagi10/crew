//! When a mark is no longer good, and what a Shift+click leaves alone.
use super::tests::*;
use super::{Row, Witness};
use crate::chatmsgs::tests::msg;
use crate::pane::PaneContent;
use crate::pointer::prog::app_tests::{app_with, feed, term_pane};
use crew_render::CellView;

fn cells(rows: &[&str]) -> Vec<CellView> {
    let row = |(r, text): (usize, &&str)| -> Vec<CellView> {
        let glyph = |(c, ch): (usize, char)| CellView {
            row: r as u16,
            col: c as u16,
            c: ch,
            ..Default::default()
        };
        text.chars().enumerate().map(glyph).collect()
    };
    rows.iter().enumerate().flat_map(row).collect()
}

fn stands(then: &[&str], now: &[&str], row: u16) -> bool {
    Witness::of(&cells(then), row).stands(&Witness::of(&cells(now), row))
}

#[test]
fn a_mark_is_good_while_its_row_and_one_neighbour_are() {
    let then = ["one", "", "two", "3s"];
    assert!(stands(&then, &then, 2));
    assert!(stands(&then, &["one", "", "two", "4s"], 2), "a clock ticks");
    assert!(stands(&then, &["", "", "two", "3s"], 2), "or above it");
    assert!(!stands(&then, &["", "one", "two", "4s"], 2), "both moved");
    assert!(!stands(&then, &["one", "", "twos", "3s"], 2), "its own row");
    // A blank row is told from another by the text round it, and how far.
    assert!(stands(&then, &then, 1));
    assert!(!stands(&then, &["two", "", "3s", ""], 1));
    assert!(!stands(
        &["one", "", "", "two"],
        &["", "one", "", "", "two"],
        2
    ));
    let blank: Row = Witness::of(&cells(&["one", "  ", "two"]), 1).here;
    assert!(blank.is_empty(), "spaces are not text");
}

#[test]
fn the_click_that_extends_does_not_toggle_the_fold_it_lands_on() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = chat();
    click(&mut app, "delta", 0, PLAIN);
    click(&mut app, "folded1", 6, SHIFT);
    assert!(!expanded(&app), "the card stayed as it was");
    let text = copied();
    assert!(
        text.starts_with("delta") && text.ends_with("folded1"),
        "{text:?}"
    );
    // A plain click does toggle it, and the rows moved: nothing to extend.
    click(&mut app, "folded1", 0, PLAIN);
    assert!(expanded(&app));
    assert!(app.grid_mark.is_none());
}

#[test]
fn text_that_moved_under_the_mark_leaves_nothing_to_extend() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = chat();
    click(&mut app, "beta", 0, PLAIN);
    // Replies until the first one's rows are pushed up.
    let long = vec!["a new reply"; 60].join("\n\n");
    say(&mut app, &long);
    app.build_frame();
    click(&mut app, "a new reply", 4, SHIFT);
    assert_eq!((selected(&app), copied()), (None, "untouched".into()));
    // That click left a mark of its own.
    click(&mut app, "a new reply", 10, SHIFT);
    assert_eq!(copied(), "w reply");
    app.scroll_at_cursor(3, true);
    assert!(app.grid_mark.is_none(), "a scroll drops it");
}

#[test]
fn a_mark_in_one_pane_is_not_extended_from_another() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut other = crate::chat::tests::pane();
    other.push_capped(msg("coder", "north south"));
    let other = with(PaneContent::Chat(other));
    let mut app = app_with(vec![chat_pane(), other, term_pane(None)], false, 0);
    crate::sysclip::put("untouched".into());
    feed(&mut app, 2, b"\x1b[2J\x1b[Hshellword");
    click(&mut app, "beta", 0, PLAIN);
    click(&mut app, "south", 4, SHIFT);
    assert_eq!(copied(), "untouched");
    click(&mut app, "north", 0, SHIFT);
    assert_eq!(copied(), "north south");
    // Nor from one that shows the very same text in the same place.
    let same = app.panes[1].grid;
    app.panes[0].grid = same;
    if let PaneContent::Chat(c) = &mut app.panes[0].content {
        c.messages.clear();
        c.push_capped(msg("coder", "north south"));
    }
    let origin = (4, 4);
    app.grid_mark_at(1, origin, super::Grain::Cell);
    assert!(app.grid_mark_holds(1, origin));
    assert!(!app.grid_mark_holds(0, origin), "another pane's mark");
    // A terminal keeps its own mark, and clears what was lit elsewhere.
    click(&mut app, "shellword", 2, SHIFT);
    assert!(app.cell_sel.is_none());
}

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

#[test]
fn what_is_lit_stays_lit_until_the_shift_click_is_let_go() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = chat();
    drag(&mut app, ("beta", 0), ("beta", 3), PLAIN);
    point(&mut app, "folded1", 6);
    press(&mut app, SHIFT);
    assert_eq!(washed(&mut app), "beta");
    // Its text moves before the button comes up: nothing left to extend, and
    // still not a click on the fold.
    let long = vec!["a new reply"; 60].join("\n\n");
    say(&mut app, &long);
    release(&mut app);
    assert_eq!((selected(&app), copied()), (None, "beta".into()));
    assert!(!expanded(&app));
}

#[test]
fn shift_on_a_plan_button_still_presses_it() {
    let _g = crate::app::theme_test_guard();
    let _h = crate::linkhover::test_guard();
    let mut app = chat();
    if let PaneContent::Chat(c) = &mut app.panes[0].content {
        c.plan_pending = true;
    }
    click(&mut app, "beta", 0, PLAIN);
    click(&mut app, "run", 0, SHIFT);
    let PaneContent::Chat(c) = &app.panes[0].content else {
        unreachable!()
    };
    assert!(!c.plan_pending, "the plan was answered");
    assert_eq!(copied(), "untouched");
}
