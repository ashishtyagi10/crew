//! A selection in a transcript that changes under it: what it holds on to,
//! and when it lets go rather than take text nobody selected.
use super::edge_tests::{at_row, chat, guards, setup, ticks};
use crate::app::CrewApp;
use crate::chatmsgs::tests::msg;
use crate::chatselend::End;
use crate::chattool::{ToolBlock, ToolDone, ToolLine};
use crate::gridmark::tests::{click, copied, drag, press, release, washed, PLAIN, SHIFT};

/// `agent` read a file, on a line of its own under its card.
fn reads(app: &mut CrewApp, agent: &str) {
    let done = ToolDone {
        ok: true,
        ms: 1,
        text: String::new(),
    };
    chat(app).tools.blocks.push(ToolBlock {
        agent_id: 1,
        agent: agent.into(),
        lines: vec![ToolLine {
            kind: crate::chattoolkind::LineKind::Tool,
            label: "fs:read".into(),
            args: String::new(),
            args_short: "apple".into(),
            started_ms: 0,
            done: Some(done),
            show_text: false,
        }],
        anchor: None,
        settled: false,
        expanded: false,
    });
}

fn types(app: &mut CrewApp, text: &str) {
    chat(app).absorb_delta("planner".into(), text.into(), false);
    // On screen in full, whatever the typewriter would still hold back.
    chat(app).reveals.clear();
}

#[test]
fn a_tool_line_stays_selected_while_the_reply_over_it_grows() {
    let _g = guards();
    let mut app = setup();
    types(&mut app, "north");
    reads(&mut app, "planner");
    drag(&mut app, ("fs:read", 0), ("apple", 4), PLAIN);
    assert_eq!(copied(), "fs:read apple");
    types(&mut app, "\n\nsouth\n\neast\n\nwest");
    assert_eq!(washed(&mut app), "fs:readapple");
    // Settled, the block folds to one line over the reply: those words are
    // nowhere, and the reply's are not taken for them.
    let text = "north\n\nsouth\n\neast\n\nwest".to_string();
    chat(&mut app).absorb_message("planner".into(), text, "7000".into(), String::new());
    assert_eq!(app.pane_selection_text(0), None);
    assert_eq!(washed(&mut app), "");
}

#[test]
fn a_reply_that_lands_inside_the_selection_ends_it() {
    let _g = guards();
    let mut app = setup();
    reads(&mut app, "scout");
    drag(&mut app, ("para 59", 0), ("apple", 4), PLAIN);
    assert!(copied().ends_with("apple"), "{:?}", copied());
    chat(&mut app).push_capped(msg("coder", "never selected"));
    assert_eq!(app.pane_selection_text(0), None);
}

#[test]
fn the_last_word_being_typed_may_wrap_off_the_line() {
    let _g = guards();
    let mut app = setup();
    let cols = usize::from(app.panes[0].grid.cols);
    let line = "word ".repeat(cols / 5 - 1);
    types(&mut app, &format!("{line}en"));
    click(&mut app, "para 59", 0, PLAIN);
    let last = f32::from(app.panes[0].grid.rows) - 1.0;
    press(&mut app, PLAIN);
    at_row(&mut app, last);
    app.selection_drag();
    types(&mut app, "ormouslylong and on");
    release(&mut app);
    assert!(copied().trim_end().ends_with("word"), "{:?}", copied());
}

#[test]
fn a_click_run_on_blank_takes_nothing_and_leaves_its_mark() {
    let _g = guards();
    let mut app = setup();
    // The blank line over the last paragraph.
    click(&mut app, "para 59", 0, PLAIN);
    app.last_click = None;
    app.cursor.1 -= app.content_px(0).unwrap().3;
    app.cursor.0 += 200.0;
    for _ in 0..2 {
        press(&mut app, PLAIN);
        release(&mut app);
    }
    assert_eq!(copied(), "untouched");
    click(&mut app, "para 59", 6, SHIFT);
    assert_eq!(copied().trim(), "para 59");
    // Over a transcript shorter than the pane there is no line to take.
    let c = chat(&mut app);
    c.messages.clear();
    c.push_capped(msg("coder", "alpha beta"));
    crate::sysclip::put("untouched".into());
    at_row(&mut app, 3.0);
    app.last_click = None;
    for _ in 0..3 {
        press(&mut app, PLAIN);
        release(&mut app);
    }
    assert_eq!(copied(), "untouched");
}

#[test]
fn over_a_streams_tail_the_pointer_has_not_left_the_transcript() {
    let _g = guards();
    let mut app = setup();
    types(&mut app, "north");
    crate::scroll::scroll_pane(&mut app.panes[0], 20);
    let (g, back) = (app.panes[0].grid, chat(&mut app).scroll);
    let (top, rows) = chat(&mut app).sel_rows(g).unwrap();
    let end = top + rows;
    assert_eq!(chat(&mut app).sel_reach(g), Some((top, end + 2)));
    at_row(&mut app, 4.0);
    press(&mut app, PLAIN);
    at_row(&mut app, f32::from(end) + 1.0);
    app.selection_drag();
    assert_eq!(ticks(&mut app, 1_000, 60), 0);
    assert_eq!(chat(&mut app).scroll, back);
    at_row(&mut app, f32::from(end) + 2.0);
    app.selection_drag();
    assert!(ticks(&mut app, 9_000, 60) > 0, "and past it, it has");
}

#[test]
fn a_press_on_a_card_still_sliding_in_is_on_the_line_drawn_there() {
    let _g = crate::app::theme_test_guard();
    crate::motion::set_level(crate::motion::MotionLevel::Full);
    let mut p = crate::chat::tests::pane();
    let mut said = |text: &str, ts: &str| {
        let mut m = msg("coder", text);
        m.ts = ts.into();
        p.push_capped(m);
    };
    said("old", "1000");
    said("new", "5000");
    let off = |now, scroll, last: bool| {
        p.laid(60, now, |l| {
            let at = if last { l.total - 1 } else { 1 };
            crate::chatglide::slid(l, scroll, at)
        })
    };
    assert_eq!(off(5_000, 0, true), 1);
    assert_eq!(off(5_000, 0, false), 0, "the card above does not move");
    assert_eq!(off(5_000, 3, true), 0, "scrolled back nothing slides");
    assert_eq!(off(15_000, 0, true), 0, "in place");
    crate::motion::set_level(crate::motion::MotionLevel::Off);
}

#[test]
fn an_end_on_a_header_outlives_its_clock() {
    let _g = guards();
    let mut p = crate::chat::tests::pane();
    let mut m = msg("coder", "north");
    m.ts = "1000".into();
    p.push_capped(m);
    let end = p.laid_lines(60, 200_000, |l, lines| End::at(l, lines, 0, 40));
    let end = end.unwrap();
    let words = |lines: &[crate::chatbody::CardLine]| lines[0].iter().map(|c| c.c).collect();
    let said = |now| p.laid_lines(60, now, |_, lines| -> String { words(lines) });
    assert_ne!(said(200_000), said(900_000), "the header says how long ago");
    let now = p.laid_lines(60, 900_000, |l, lines| end.spot(l, lines));
    assert_eq!(now, Some((0, 40)));
}
