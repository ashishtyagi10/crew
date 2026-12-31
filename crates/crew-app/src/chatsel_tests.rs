//! What becomes of a selection in a transcript after it is made, and what a
//! click run and the composer do; `chatseledge_tests` pulls it past the edge.
use super::edge_tests::{at_row, chat, guards, setup, setup_beside, ticks};
use crate::app::CrewApp;
use crate::chatmsgs::tests::msg;
use crate::gridmark::tests::{click, copied, drag, point, press, release, washed, with};
use crate::gridmark::tests::{PLAIN, SHIFT};
use crate::pane::PaneContent;

#[test]
fn a_selection_stays_on_its_text_through_the_wheel_and_a_new_reply() {
    let _g = guards();
    let mut app = setup();
    drag(&mut app, ("para 55", 0), ("para 56 end", 10), PLAIN);
    let want = "para 55 end\n\n para 56 end";
    assert_eq!(copied(), want);
    assert_eq!(washed(&mut app), "para55endpara56end");
    app.scroll_at_cursor(3, true);
    assert_eq!(washed(&mut app), "para55endpara56end", "the wheel");
    chat(&mut app).push_capped(msg("planner", "a word"));
    assert_eq!(washed(&mut app), "para55endpara56end", "a reply");
    app.scroll_at_cursor(100, true);
    assert_eq!(washed(&mut app), "", "out of view");
    assert_eq!(app.pane_selection_text(0).as_deref(), Some(want));
    // And the click that was its mark can be carried on from here.
    click(&mut app, "tell me", 0, SHIFT);
    let text = copied();
    assert!(text.starts_with("tell me"), "{text:?}");
    assert!(text.ends_with("para 54 end\n\n p"), "{text:?}");
}

#[test]
fn a_streaming_reply_that_settles_keeps_what_was_selected_in_it() {
    let _g = guards();
    let mut app = setup();
    let c = chat(&mut app);
    c.absorb_delta("planner".into(), "north south".into(), false);
    // On screen in full, whatever the typewriter would still hold back.
    c.reveals.clear();
    drag(&mut app, ("north", 0), ("south", 4), PLAIN);
    assert_eq!(copied(), "north south");
    let c = chat(&mut app);
    let (who, text) = ("planner".to_string(), "north south\n\nwest".to_string());
    c.absorb_message(who, text, "7000".into(), String::new());
    assert_eq!(washed(&mut app), "northsouth");
    assert_eq!(app.pane_selection_text(0).as_deref(), Some("north south"));
}

#[test]
fn it_lapses_with_its_card_or_when_the_text_is_laid_out_another_way() {
    let _g = guards();
    let mut app = setup();
    let pick = |app: &mut CrewApp| {
        drag(app, ("para 58", 0), ("para 58 end", 10), PLAIN);
        assert_eq!(app.pane_selection_text(0).as_deref(), Some("para 58 end"));
    };
    pick(&mut app);
    chat(&mut app).show_source = true;
    assert_eq!(app.pane_selection_text(0), None, "raw text");
    assert_eq!(washed(&mut app), "");
    chat(&mut app).show_source = false;
    assert!(app.pane_selection_text(0).is_some(), "and back");
    chat(&mut app).compact_view = true;
    assert_eq!(app.pane_selection_text(0), None, "one line a card");
    chat(&mut app).compact_view = false;
    app.panes[0].grid.cols -= 1;
    assert_eq!(app.pane_selection_text(0), None, "another width");
    app.panes[0].grid.cols += 1;
    chat(&mut app).messages.pop();
    assert_eq!(app.pane_selection_text(0), None, "its card is gone");
    let g = app.panes[0].grid;
    assert!(!chat(&mut app).sel_holds(g), "nothing to extend");
}

#[test]
fn words_and_lines_stay_whole_across_the_edge() {
    let _g = guards();
    let mut app = setup();
    click(&mut app, "para 59 end", 9, PLAIN);
    press(&mut app, PLAIN);
    assert_eq!(app.pane_selection_text(0).as_deref(), Some("end"));
    point(&mut app, "para 58 end", 1);
    app.selection_drag();
    release(&mut app);
    assert_eq!(copied(), "para 58 end\n\n para 59 end");
    // A third press takes the line, and a pull past the top more of them.
    app.last_click = None;
    for _ in 0..2 {
        click(&mut app, "para 59 end", 6, PLAIN);
    }
    press(&mut app, PLAIN);
    assert_eq!(app.pane_selection_text(0).as_deref(), Some(" para 59 end"));
    at_row(&mut app, 0.0);
    app.selection_drag();
    ticks(&mut app, 1_000, 60);
    release(&mut app);
    let text = copied();
    assert!(text.ends_with("para 59 end"), "{text:?}");
    let rows = usize::from(app.panes[0].grid.rows);
    assert!(text.lines().count() > rows, "past one screen");
}

#[test]
fn the_composer_selects_by_cells_and_one_selection_is_lit_at_a_time() {
    let _g = guards();
    let mut app = setup();
    chat(&mut app).input = "draft words".into();
    drag(&mut app, ("para 59", 0), ("para 59 end", 10), PLAIN);
    drag(&mut app, ("draft", 0), ("words", 4), PLAIN);
    assert_eq!(copied(), "draft words");
    assert!(chat(&mut app).sel.is_none() && app.cell_sel.is_some());
    assert_eq!(washed(&mut app), "draftwords");
    drag(&mut app, ("para 59", 0), ("para 59 end", 10), PLAIN);
    assert!(app.cell_sel.is_none());
    assert_eq!(washed(&mut app), "para59end");
    // A press in another pane puts it out.
    app.drop_chat_sels(Some(0));
    assert!(chat(&mut app).sel.is_some());
    app.drop_chat_sels(Some(1));
    assert!(chat(&mut app).sel.is_none());
}

#[test]
fn a_click_alone_selects_nothing_and_shift_in_the_composer_takes_the_rest() {
    let _g = guards();
    let mut app = setup();
    chat(&mut app).input = "draft words".into();
    click(&mut app, "para 59", 0, PLAIN);
    assert!(chat(&mut app).sel.is_some(), "a mark");
    assert_eq!(app.pane_selection_text(0), None);
    assert_eq!(washed(&mut app), "");
    click(&mut app, "words", 1, SHIFT);
    assert_eq!(copied(), "para 59 end");
    // A plain click there puts the mark in the composer.
    app.last_click = None;
    click(&mut app, "words", 1, PLAIN);
    assert!(chat(&mut app).sel.is_none());
    click(&mut app, "words", 4, SHIFT);
    assert_eq!(copied(), "ords");
    // Nor does the composer's older mark outlive a click on the transcript.
    click(&mut app, "para 59", 0, PLAIN);
    crate::sysclip::put("untouched".into());
    click(&mut app, "draft", 0, SHIFT);
    assert_eq!(copied(), "para 59 end");
}

#[test]
fn the_wheel_under_a_held_double_click_carries_it_on() {
    let _g = guards();
    let mut app = setup();
    click(&mut app, "para 59 end", 0, PLAIN);
    press(&mut app, PLAIN);
    point(&mut app, "para 58 end", 6);
    app.selection_drag();
    app.scroll_at_cursor(4, true);
    assert!(app.drag.is_some(), "still held");
    assert_eq!(ticks(&mut app, 1_000, 3), 1, "once per scroll");
    release(&mut app);
    let text = copied();
    let two_up = text.starts_with(" para 56") || text.starts_with("56 ");
    assert!(two_up && text.ends_with(" para"), "{text:?}");
}

#[test]
fn a_press_in_an_edited_document_puts_out_what_a_chat_had_lit() {
    let _g = guards();
    let doc = crate::viewpane::mousesel::tests::doc("alpha beta\n");
    let mut app = setup_beside(vec![with(PaneContent::View(doc))]);
    drag(&mut app, ("para 59", 0), ("para 59 end", 10), PLAIN);
    assert!(chat(&mut app).sel.is_some());
    app.panes.swap(0, 1);
    at_row(&mut app, 0.0);
    assert!(app.view_edit_click(), "the document's press");
    app.panes.swap(0, 1);
    assert!(chat(&mut app).sel.is_none());
}

#[test]
fn a_press_in_another_chat_puts_out_the_first() {
    let _g = guards();
    let mut other = crate::chat::tests::pane();
    other.push_capped(msg("coder", "north south"));
    let mut app = setup_beside(vec![with(PaneContent::Chat(other))]);
    drag(&mut app, ("para 59", 0), ("para 59 end", 10), PLAIN);
    drag(&mut app, ("north", 0), ("north", 4), PLAIN);
    assert_eq!(app.pane_selection_text(1).as_deref(), Some("north"));
    assert_eq!(app.pane_selection_text(0), None);
    assert_eq!(washed(&mut app), "north");
}
