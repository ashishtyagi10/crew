use super::{answered, unanswered, LastReply};
use crate::metatag::{tagged, SUB};
use crate::PluginEvent;
use crew_hive::provider::cutoff::CUT_OFF;

const CUT: &str =
    "Now let me run the tests:\n\nstopped \u{2014} the model's next reply failed: 429";

fn heard(replies: &[(&str, &str, &str)]) -> LastReply {
    let last = LastReply::default();
    for (sender, text, meta) in replies {
        last.hear(&PluginEvent::Message {
            channel: "crew".into(),
            sender: (*sender).into(),
            text: (*text).into(),
            ts: String::new(),
            meta: (*meta).into(),
        });
    }
    last
}

#[test]
fn an_error_a_limit_and_a_cut_reply_are_no_answers() {
    for text in [
        CUT,
        "[error] HTTP 400",
        "\u{2717} failed: api error: 429",
        "[stopped] thread terminated: hop limit 8 reached",
        CUT_OFF,
    ] {
        assert!(unanswered(text), "{text}");
        let head = heard(&[("smith \u{2192} user", text, "task:1")]);
        assert_eq!(head.heads(None), Some("failed"), "{text}");
    }
    // Words with the mark under them are an answer, in part.
    let part = format!("Fixed the first half.\n\n{CUT_OFF}");
    for text in ["", "Fixed.", "It logged [error] twice.\nFixed.", &part] {
        assert!(!unanswered(text), "{text}");
    }
}

/// The last reply decides, in both directions: a judge's re-ask or a `/loop` round that answers
/// after a cut one finished the task, and a round cut after a whole one did not.
#[test]
fn the_last_reply_decides() {
    let whole = ("smith \u{2192} user", "Fixed; both pass.", "task:1");
    let cut = ("smith \u{2192} user", CUT, "task:1");
    assert_eq!(heard(&[]).heads(None), None);
    assert_eq!(heard(&[cut, whole]).heads(None), None);
    assert_eq!(heard(&[whole, cut]).heads(None), Some("failed"));
}

/// Smith's notes and a sub-agent's card neither fail a turn nor clear it.
#[test]
fn notes_and_sub_cards_are_not_the_reply() {
    let sub = tagged("task:1", &tagged(SUB, "3.2s"));
    let cut = ("smith \u{2192} user", CUT, "task:1");
    let after = heard(&[
        cut,
        ("agent smith", "loop stopped after 3 rounds", "task:1"),
        ("coder \u{2192} user", "my part is done", &sub),
    ]);
    assert_eq!(after.heads(None), Some("failed"));
    let clean = heard(&[
        ("agent smith", "[error] no language server", "task:1"),
        ("coder \u{2192} user", CUT, &sub),
    ]);
    assert_eq!(clean.heads(None), None);
}

/// The task's own ending outranks the reply's: a `/stop` reads `stopped`, not `failed`.
#[test]
fn the_tasks_own_ending_comes_first() {
    let cut = heard(&[("smith \u{2192} user", CUT, "task:1")]);
    assert_eq!(cut.heads(Some("stopped")), Some("stopped"));
}

/// A fan is all sub cards and a swarm nobody merged ends on one worker's: the broker says how
/// each stands, over whatever the last card was.
#[test]
fn the_brokers_own_word_on_the_answer_decides() {
    let answer = |whole| PluginEvent::Answer {
        text: "2 calls".into(),
        whole,
        meta: String::new(),
    };
    let part = heard(&[("docs-reader", "2 calls", "task:1")]);
    part.hear(&answer(false));
    assert_eq!(part.heads(None), Some("failed"));
    let lost = heard(&[("docs-reader", CUT, "task:1")]);
    lost.hear(&answer(true));
    assert_eq!(lost.heads(None), None);
}

/// The repair pass's caller gets a `Result` alone: a model that died in it was an `Ok`.
#[test]
fn work_that_ended_with_no_answer_is_an_error_to_its_caller() {
    let run = |text: &str| {
        let mut passed_on = 0;
        let mut emit = |_: PluginEvent| {
            passed_on += 1;
            Ok(())
        };
        let ev = PluginEvent::Message {
            sender: "smith \u{2192} user".into(),
            text: text.into(),
            ts: String::new(),
            meta: String::new(),
            channel: String::new(),
        };
        let res = answered(&mut emit, |send| send(ev));
        assert_eq!(passed_on, 1, "the pane still gets the card");
        res
    };
    assert!(run("fixed it").is_ok());
    assert!(run(CUT).is_err());
    let own = answered(&mut |_| Ok(()), |_| anyhow::bail!("no planner"));
    assert_eq!(own.unwrap_err().to_string(), "no planner");
}
