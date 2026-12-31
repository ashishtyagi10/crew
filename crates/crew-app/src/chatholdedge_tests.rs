//! The places a held window can start at, and what becomes of one whose card
//! folds, moves or goes away.
use super::tests::{paras, reading, rows, say, top, COLS, ROWS};
use crate::chat::tests::pane;
use crate::chat::ChatPane;
use crate::motion::{set_level, MotionLevel};

/// The gap over a card, a block above its header, and the blocks after the
/// last card are all places a window can start.
#[test]
fn every_line_of_the_transcript_can_be_held() {
    let _g = crate::app::motion_test_guard();
    set_level(MotionLevel::Off);
    let mut p = pane();
    for i in 0..4 {
        let who = format!("agent{i}");
        p.absorb_thought(who.clone(), "a thought".into());
        p.absorb_message(who, paras("w", 9), format!("{}", 1000 + i), String::new());
    }
    // One that led to no reply, opened, and taller than the window.
    p.absorb_thought("nobody".into(), "an orphan\n".repeat(30));
    p.thoughts.abandon(0);
    p.thoughts.settled[4].expanded = true;
    let text = |l: &crate::chatbody::CardLine| l.iter().map(|c| c.c).collect::<String>();
    let all: Vec<String> = {
        let (msgs, view) = (p.visible_messages(), p.view());
        let now = crate::chattime::unix_now_ms();
        let lines = crate::chatmsgs::card_lines(&msgs, COLS.into(), now, view);
        lines.iter().map(text).collect()
    };
    p.scroll(all.len() as i32, COLS, ROWS);
    for (i, line) in all.iter().enumerate() {
        if p.scroll == 0 {
            assert!(i > 40, "walked the whole transcript");
            return;
        }
        p.push_note("a note".into());
        let drawn = &rows(&p)[..4];
        assert_eq!(drawn[0].1, *line, "line {i}, {:?}", p.hold);
        assert_eq!(drawn[1].1, all[i + 1], "line {i}, {:?}", p.hold);
        p.messages.pop();
        p.scroll(-1, COLS, ROWS);
    }
    panic!("never reached the bottom");
}

/// Opening a block above the text you read grows away from it; opening the
/// one on the top row leaves the row you clicked where it is.
#[test]
fn opening_a_block_leaves_the_top_row_alone() {
    let _g = crate::app::motion_test_guard();
    set_level(MotionLevel::Off);
    let mut p = pane();
    say(&mut p, "user", &paras("ask", 9), "1000");
    p.absorb_thought("coder".into(), "one\ntwo\nthree\nfour".into());
    p.absorb_message(
        "coder".into(),
        paras("line", 40),
        "2000".into(),
        String::new(),
    );
    let block = p.laid(COLS, 0, |l| l.total - l.spans[1].start);
    let budget = usize::from(crate::chatplace::msg_rows_budget(&p, COLS, ROWS));
    p.scroll((block - budget) as i32, COLS, ROWS);
    let head = rows(&p)[0].clone();
    p.thoughts.settled[0].expanded = true;
    let open = rows(&p);
    assert_ne!(open[1], rows(&reading(12))[1]);
    assert_eq!(open[0].0, head.0);
    assert!(
        open[1].1.contains("one") || open[2].1.contains("one"),
        "{open:?}"
    );
    p.thoughts.settled[0].expanded = false;
    p.scroll(-6, COLS, ROWS);
    let held = top(&p);
    p.thoughts.settled[0].expanded = true;
    assert_eq!(top(&p), held, "the block opened above the window");
}

/// The transcript's cap folds the oldest cards away in one batch.
#[test]
fn the_cap_leaves_a_kept_card_in_place_and_a_folded_one_at_its_heir() {
    let _g = crate::app::motion_test_guard();
    set_level(MotionLevel::Off);
    let fill = |back: i32| {
        let mut p = pane();
        let more = |p: &mut ChatPane, from: usize, to: usize| {
            for i in from..to {
                say(p, "user", &format!("m{i}."), &format!("{}", 1000 + i));
            }
        };
        more(&mut p, 0, ChatPane::TRANSCRIPT_CAP - 100);
        p.scroll(back, COLS, ROWS);
        let held = top(&p);
        more(
            &mut p,
            ChatPane::TRANSCRIPT_CAP - 100,
            ChatPane::TRANSCRIPT_CAP + 1,
        );
        assert!(p.folded > 40, "{}", p.folded);
        (held, top(&p), p.folded)
    };
    let (held, now, _) = fill(30);
    assert_eq!(now, held, "a card the fold kept");
    let (held, now, folded) = fill(1_000_000);
    assert!(held.iter().any(|(_, t)| t.contains("m0.")), "{held:?}");
    let first = format!("m{folded}.");
    assert!(
        now.iter().any(|(_, t)| t.contains(&first)),
        "{first} {now:?}"
    );
}

/// Notes carry no stamp, so one is told from another by where it stood.
#[test]
fn cards_alike_in_name_and_stamp_are_told_apart() {
    let _g = crate::app::motion_test_guard();
    set_level(MotionLevel::Off);
    let mut p = pane();
    for i in 0..40 {
        say(&mut p, "user", &format!("m{i}."), "");
    }
    p.scroll(20, COLS, ROWS);
    assert_eq!(p.position(COLS, ROWS).0, 20);
    let held = top(&p);
    say(&mut p, "user", "one more", "");
    assert_eq!(top(&p), held);
}

/// Ctrl+O folds the card being read to two lines: the reader is left on it,
/// not as many lines further on as it used to have.
#[test]
fn a_card_that_shrinks_keeps_the_reader() {
    let _g = crate::app::motion_test_guard();
    set_level(MotionLevel::Off);
    let mut p = pane();
    say(&mut p, "coder", &paras("old", 40), "1000");
    for i in 0..60 {
        say(&mut p, "user", &format!("m{i}."), &format!("{}", 2000 + i));
    }
    let (back, _) = p.position(COLS, ROWS);
    assert_eq!(back, 0);
    p.scroll(1_000_000, COLS, ROWS);
    p.scroll(-40, COLS, ROWS);
    assert!(rows(&p)[1].1.contains("old") || rows(&p)[0].1.contains("old"));
    p.compact_view = true;
    assert!(rows(&p)[0].1.contains("old 0"), "{:?}", top(&p));
}

#[test]
fn a_find_jump_is_held_too() {
    let _g = crate::app::motion_test_guard();
    set_level(MotionLevel::Off);
    let mut p = reading(12);
    p.find = Some(crate::chatfind::ChatFind {
        query: "old 5".into(),
        ..Default::default()
    });
    crate::chatfind::jump(&mut p, COLS, ROWS);
    let held = top(&p);
    assert!(rows(&p).iter().any(|(_, t)| t.contains("old 5")));
    p.absorb_message(
        "planner".into(),
        paras("new", 60),
        "3000".into(),
        String::new(),
    );
    assert_eq!(top(&p), held);
    // The wash is on the match, still.
    let is = |t: &str| t.trim() == "old 5";
    let row = rows(&p).iter().find(|(_, t)| is(t)).unwrap().0;
    let hl = crew_theme::theme().find_hl_bg;
    let cells = p.cells(COLS, ROWS);
    assert!(
        cells.iter().any(|c| c.row == row && c.bg == hl),
        "row {row}"
    );
}

/// The step is from what is drawn: a reply that has landed and is not typed
/// yet is no distance.
#[test]
fn a_scroll_begins_at_the_line_on_screen() {
    let _g = crate::app::motion_test_guard();
    set_level(MotionLevel::Full);
    let mut p = reading(0);
    p.absorb_delta("planner".into(), paras("new", 30), false);
    // Not one character of it for the next minute, however slow the machine.
    p.reveals[0].state.at_ms += 60_000;
    let was = rows(&p)[0].1.clone();
    p.scroll(5, COLS, ROWS);
    assert_eq!(rows(&p)[5].1, was, "five lines up, no more");
}
