use super::fix::*;
use super::*;
use crate::chatfork::Fork;

/// `f` pressed on row `row` of the list (0 = newest).
fn fork_at(p: &mut ChatPane, row: usize) -> Option<ChatAction> {
    key(p, ChatInput::Rewind);
    for _ in 0..row {
        key(p, ChatInput::Down);
    }
    p.on_input(ChatInput::Char('f'), &std::env::temp_dir())
}

fn forked(a: Option<ChatAction>) -> Fork {
    match a {
        Some(ChatAction::Fork(f)) => *f,
        _ => panic!("expected a fork action"),
    }
}

fn texts(f: &Fork) -> Vec<&str> {
    f.messages.iter().map(|m| m.text.as_str()).collect()
}

#[test]
fn the_key_forks_before_the_highlighted_message() {
    let (mut p, _) = history();
    let f = forked(fork_at(&mut p, 0));
    assert_eq!(f.text, "now add tests");
    assert_eq!(
        texts(&f),
        [
            "fix the parser",
            "done, parser fixed",
            "/diff",
            "no changes"
        ]
    );
    assert!(p.rewind.sel.is_none(), "the list closes");
    let f = forked(fork_at(&mut p, 1));
    assert_eq!((f.text.as_str(), f.messages.len()), ("fix the parser", 0));
}

#[test]
fn transcript_and_broker_turns_are_cut_at_the_same_message() {
    let (mut p, _) = history();
    for row in 0..2 {
        let f = forked(fork_at(&mut p, row));
        let kept: Vec<&str> = f.messages.iter().map(|m| m.text.as_str()).collect();
        assert!(
            !kept.contains(&f.text.as_str()),
            "the picked message is cut"
        );
        for (asked, answered) in &f.turns {
            assert!(
                kept.contains(&asked.as_str()),
                "{asked} is in the kept transcript"
            );
            assert!(kept.iter().any(|t| t.contains(answered.as_str())));
            assert_ne!(asked, &f.text);
        }
    }
    let f = forked(fork_at(&mut p, 0));
    // the inline /diff is a message but not a turn: no task ever started for it
    assert_eq!(
        f.turns,
        [(
            "fix the parser".to_string(),
            "done, parser fixed".to_string()
        )]
    );
}

#[test]
fn the_original_pane_and_its_broker_are_untouched() {
    let (mut p, file) = history();
    let (n, marks, input) = (p.messages.len(), p.rewind.marks.len(), p.input.clone());
    forked(fork_at(&mut p, 0));
    assert_eq!(
        (p.messages.len(), p.rewind.marks.len(), p.input.clone()),
        (n, marks, input)
    );
    assert_eq!(p.messages.last().unwrap().text, "tests added");
    assert!(
        sent(&file, 1).is_empty(),
        "nothing at all went to the original broker"
    );
}

#[test]
fn the_new_pane_holds_the_copy_the_message_and_the_note() {
    let (mut src, _) = history();
    let f = forked(fork_at(&mut src, 0));
    let (mut new, file) = pane();
    new.adopt_fork(f, "agent smith");
    assert_eq!(new.input, "now add tests");
    assert!(
        new.rewind.marks.is_empty(),
        "task numbers belong to the other broker"
    );
    assert_eq!(new.messages.len(), 5);
    let note = &new.messages.last().unwrap().text;
    assert_eq!(
        note,
        "forked from agent smith before \u{201c}now add tests\u{201d} \u{2014} same files; this pane's replies start here"
    );
    let lines = sent(&file, 1);
    assert_eq!(
        lines[0],
        r#"{"type":"fork","turns":[["fix the parser","done, parser fixed"]]}"#
    );
}

#[test]
fn several_replies_to_one_ask_are_named_and_the_hint_names_the_key() {
    let (mut p, _) = pane();
    let n = user(&mut p, "10", "review it");
    started(&mut p, 1, n);
    say(&mut p, "planner", "11", "plan ok");
    say(&mut p, "agent smith", "12", "task #1 done");
    say(&mut p, "reviewer", "13", "lgtm");
    let n = user(&mut p, "20", "ship it");
    started(&mut p, 2, n);
    say(&mut p, "coder", "21", "shipped");
    key(&mut p, ChatInput::Rewind);
    assert!(card_text(&p).contains("f forks"));
    let f = forked(p.on_input(ChatInput::Char('f'), &std::env::temp_dir()));
    assert_eq!(
        f.turns,
        [(
            "review it".to_string(),
            "planner: plan ok\n\nreviewer: lgtm".to_string()
        )]
    );
}

#[test]
fn a_message_folded_out_of_the_pane_cannot_be_forked() {
    let (mut p, _) = history();
    p.folded = 3; // a fold marker sits before index 0 in spirit: nothing may precede it
    let a = fork_at(&mut p, 1);
    assert!(a.is_none() && p.messages.last().unwrap().text.starts_with("fork:"));
}

#[test]
fn a_command_answered_inline_is_not_a_turn_even_when_an_agent_replied() {
    let (mut p, _) = pane();
    let n = user(&mut p, "10", "fix it");
    started(&mut p, 1, n);
    say(&mut p, "coder", "11", "fixed");
    user(&mut p, "20", "/status"); // no task starts for it
    say(&mut p, "coder", "21", "all green");
    let n = user(&mut p, "30", "next");
    started(&mut p, 2, n);
    let f = forked(fork_at(&mut p, 0));
    assert_eq!(f.turns, [("fix it".to_string(), "fixed".to_string())]);
}

/// A tool-using turn draws a card per call; the broker remembers only the answer, so the
/// seed must too — tool cards would crowd it out of the thread's clipped 3 KiB.
#[test]
fn tool_cards_are_not_part_of_the_seeded_answer() {
    let (mut p, _) = pane();
    let n = user(&mut p, "10", "fix it");
    started(&mut p, 1, n);
    say(&mut p, "coder", "11", "[tool] fs:read {\"path\":\"a.rs\"}");
    say(&mut p, "coder", "12", "[tool] sys:edit {\"path\":\"a.rs\"}");
    say(&mut p, "coder", "13", "fixed it in a.rs");
    let n = user(&mut p, "20", "next");
    started(&mut p, 2, n);
    let f = forked(fork_at(&mut p, 0));
    assert_eq!(
        f.turns,
        [("fix it".to_string(), "fixed it in a.rs".to_string())]
    );
}
