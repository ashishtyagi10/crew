use crate::chat::tests::pane;
use crate::chat::ChatPane;
use crate::chatlayout::Message;
use crate::motion::{set_level, MotionLevel};

pub(super) const COLS: u16 = 60;
pub(super) const ROWS: u16 = 24;

pub(super) fn say(p: &mut ChatPane, sender: &str, text: &str, ts: &str) {
    p.push_capped(Message {
        sender: sender.into(),
        text: text.into(),
        ts: ts.into(),
        meta: String::new(),
        usage: None,
        expanded: false,
    });
}

/// `n` paragraphs of one short line each, `{tag} 0` first.
pub(super) fn paras(tag: &str, n: usize) -> String {
    (0..n).map(|i| format!("{tag} {i}\n\n")).collect()
}

/// The transcript's drawn rows as `(row, text)`.
pub(super) fn rows(p: &ChatPane) -> Vec<(u16, String)> {
    crate::chatplace::placed_lines(p, COLS, ROWS)
        .iter()
        .map(|(r, l)| (*r, l.iter().map(|c| c.c).collect()))
        .collect()
}

/// The first four drawn rows: what the reader's eye is on.
pub(super) fn top(p: &ChatPane) -> Vec<(u16, String)> {
    rows(p)[..4].to_vec()
}

/// A long answer, scrolled back `up` lines.
pub(super) fn reading(up: i32) -> ChatPane {
    let mut p = pane();
    say(&mut p, "user", "hello", "1000");
    say(&mut p, "coder", &paras("old", 40), "2000");
    p.scroll(up, COLS, ROWS);
    p
}

#[test]
fn the_text_stands_still_while_a_reply_streams_and_settles_below() {
    let _g = crate::app::motion_test_guard();
    set_level(MotionLevel::Off);
    let mut p = reading(12);
    let held = top(&p);
    for i in 0..10 {
        p.absorb_delta("planner".into(), format!("new {i}\n\n"), false);
        assert_eq!(top(&p), held, "after delta {i}");
    }
    let text = paras("new", 10);
    p.absorb_message("planner".into(), text, "3000".into(), String::new());
    assert_eq!(top(&p), held, "settled");
    assert_eq!(p.unread, 1, "and the pill says something is new");
    p.absorb_message(
        "planner".into(),
        "more".into(),
        "4000".into(),
        String::new(),
    );
    assert_eq!(top(&p), held, "a second reply");
}

/// A stream that starts while you read back also seats its two-row tail: the
/// window loses rows at its foot, not at its head.
#[test]
fn the_tail_takes_its_rows_from_the_foot_of_the_window() {
    let _g = crate::app::motion_test_guard();
    set_level(MotionLevel::Off);
    let mut p = reading(12);
    let (held, n) = (top(&p), rows(&p).len());
    p.absorb_delta("planner".into(), "x".into(), false);
    assert_eq!(rows(&p).len(), n - usize::from(crate::chattail::TAIL_ROWS));
    assert_eq!(top(&p), held);
    p.absorb_activity(String::new(), "idle", String::new());
    assert_eq!(
        (rows(&p).len(), top(&p)),
        (n, held),
        "the tail is gone again"
    );
}

/// Reading the streaming card itself: its thought and tool block stand
/// elsewhere once it settles, and its stamp is another.
#[test]
fn a_card_that_settles_under_the_reader_keeps_its_line() {
    let _g = crate::app::motion_test_guard();
    set_level(MotionLevel::Off);
    let mut p = pane();
    say(&mut p, "user", &paras("ask", 9), "1000");
    p.absorb_hive(&crew_hive::HiveEvent::ToolCall {
        agent: crew_hive::AgentId(7),
        label: "fs:read".into(),
        args: r#"{"path":"src/foo.rs"}"#.into(),
    });
    p.tools.bind("coder");
    p.absorb_thought("coder".into(), "one\ntwo\nthree\nfour".into());
    let text = paras("line", 40);
    p.absorb_delta("coder".into(), text.clone(), false);
    p.absorb_delta("planner".into(), "beside it".into(), false);
    p.scroll(30, COLS, ROWS);
    let held = top(&p);
    assert!(held.iter().any(|(_, t)| t.contains("line")), "{held:?}");
    // The other card's text moves `coder` in front of it and back.
    p.absorb_delta("coder".into(), "tail\n\n".into(), false);
    assert_eq!(top(&p), held, "cards changed places");
    p.absorb_message("coder → user".into(), text, "9000".into(), String::new());
    assert!(p.tools.blocks[0].settled, "the block moved above the reply");
    assert_eq!(top(&p), held, "settled");
}

/// The draw lays out a card as far as it is typed; the click, the thumb and
/// the find wash count all of it. Neither may move the window.
#[test]
fn a_card_still_being_typed_moves_nothing() {
    let _g = crate::app::motion_test_guard();
    set_level(MotionLevel::Full);
    let mut p = reading(12);
    let at = |p: &ChatPane, now: u64| -> Vec<(u16, String)> {
        let budget = crate::chatplace::msg_rows_budget(p, COLS, ROWS);
        let (msgs, view) = (p.visible_messages(), p.view());
        crate::chatglide::place(&msgs, COLS, budget, 1, p.scroll, view, now)
            .iter()
            .map(|(r, l)| (*r, l.iter().map(|c| c.c).collect()))
            .collect()
    };
    p.absorb_delta("planner".into(), paras("new", 30), false);
    let t0 = p.reveals[0].state.at_ms;
    let first = at(&p, t0);
    let total = |now| p.laid(COLS, now, |l| l.total);
    assert!(total(t0) + 20 < total(0), "nothing is typed yet");
    for ms in [1, 50, 130, 260, 400, 2_000] {
        assert_eq!(at(&p, t0 + ms), first, "{ms} ms in");
    }
    assert_eq!(at(&p, 0), first, "the whole text");
}

#[test]
fn the_click_and_the_thumb_follow_the_held_window() {
    let _g = crate::app::motion_test_guard();
    set_level(MotionLevel::Off);
    let mut p = reading(12);
    let (_, line) = crate::chatfold::hit_line(&p, COLS, ROWS, 1).unwrap();
    let (back, total) = p.position(COLS, ROWS);
    p.absorb_message(
        "planner".into(),
        paras("new", 10),
        "3000".into(),
        String::new(),
    );
    let (_, now) = crate::chatfold::hit_line(&p, COLS, ROWS, 1).unwrap();
    assert_eq!(now, line, "the top row is still the same line");
    let (back2, total2) = p.position(COLS, ROWS);
    assert!(total2 > total, "{total} -> {total2}");
    assert_eq!(
        back2 - back,
        total2 - total,
        "the bottom went away by that much"
    );
}

#[test]
fn scrolling_goes_on_from_the_held_line_and_the_bottom_is_followed_again() {
    let _g = crate::app::motion_test_guard();
    set_level(MotionLevel::Off);
    let mut p = reading(12);
    p.absorb_message(
        "planner".into(),
        paras("new", 10),
        "3000".into(),
        String::new(),
    );
    let two_down = rows(&p)[2].1.clone();
    p.scroll(-2, COLS, ROWS);
    assert_eq!(
        rows(&p)[0].1,
        two_down,
        "two lines on, not two from the end"
    );
    let (back, _) = p.position(COLS, ROWS);
    p.scroll(-(back as i32), COLS, ROWS);
    assert_eq!((p.scroll, p.unread), (0, 0), "at the live bottom");
    p.absorb_message(
        "planner".into(),
        "newest".into(),
        "4000".into(),
        String::new(),
    );
    let last = rows(&p).pop().unwrap().1;
    assert!(last.contains("newest"), "and it is followed: {last}");
}
