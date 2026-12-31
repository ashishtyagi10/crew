//! A held card that goes away, and a hold taken while a reply is typed.
use super::tests::{paras, reading, rows, say, top, COLS, ROWS};
use crate::chat::tests::pane;
use crate::chat::ChatPane;
use crate::chatlayout::Message;
use crate::motion::{set_level, MotionLevel};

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

/// `Esc` drops a reply half said. Who was reading it is left at the end of
/// what there is, and follows neither the count of a scroll long past nor, a
/// line at a time, whatever lands next.
#[test]
fn a_dropped_card_leaves_its_reader_at_the_end() {
    let _g = crate::app::motion_test_guard();
    set_level(MotionLevel::Off);
    let mut p = reading(0);
    p.absorb_delta("planner".into(), paras("half", 40), false);
    p.scroll(30, COLS, ROWS);
    assert!(top(&p)[0].1.contains("half") || top(&p)[1].1.contains("half"));
    p.absorb_activity(String::new(), "idle", String::new());
    assert!(p.streaming.is_empty());
    let end = |p: &ChatPane| p.position(COLS, ROWS).0;
    assert_eq!(end(&p), 0, "{:?}", rows(&p));
    p.push_note("stopped".into());
    assert_eq!(end(&p), 0, "{:?}", rows(&p));
    let late = (crate::chattime::unix_now_ms() + 9).to_string();
    p.absorb_message("coder".into(), paras("next", 40), late, String::new());
    // The note came after the card and stands in for it.
    assert!(rows(&p)[1].1.contains("stopped"), "{:?}", top(&p));
    let held = top(&p);
    p.push_note("and more".into());
    assert_eq!(top(&p), held);
}

/// A note has no stamp to look past: the card in its place stands in.
#[test]
fn a_withdrawn_note_leaves_its_reader_in_its_place() {
    let _g = crate::app::motion_test_guard();
    set_level(MotionLevel::Off);
    let mut p = pane();
    for i in 0..60 {
        say(&mut p, "user", &format!("m{i}."), &format!("{}", 1000 + i));
    }
    let note = Message {
        sender: "agent smith".into(),
        text: "still working".into(),
        ts: String::new(),
        meta: String::new(),
        usage: None,
        expanded: false,
    };
    p.messages.insert(20, note);
    let (back, at) = p.laid(COLS, 0, |l| {
        (l.total - l.spans[20].start, l.spans[20].start)
    });
    let budget = usize::from(crate::chatplace::msg_rows_budget(&p, COLS, ROWS));
    p.scroll((back - budget) as i32, COLS, ROWS);
    assert!(
        rows(&p)[1].1.contains("still working"),
        "{at} {:?}",
        top(&p)
    );
    p.messages.remove(20);
    assert!(rows(&p)[1].1.contains("m20."), "{:?}", top(&p));
}

/// The jump counts the whole text, the draw what is typed of it.
#[test]
fn a_find_jump_lands_while_a_reply_is_typed() {
    let _g = crate::app::motion_test_guard();
    set_level(MotionLevel::Full);
    let mut p = reading(0);
    p.absorb_delta("planner".into(), paras("new", 60), false);
    p.reveals[0].state.at_ms += 60_000;
    p.find = Some(crate::chatfind::ChatFind {
        query: "old 20".into(),
        ..Default::default()
    });
    crate::chatfind::jump(&mut p, COLS, ROWS);
    let shown = rows(&p);
    assert!(shown.iter().any(|(_, t)| t.trim() == "old 20"), "{shown:?}");
}
