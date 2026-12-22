//! What autopilot did reaches every place you look: the events stream, the
//! ledger and the card. Driven through the real tick on a real pty dialog.
#![cfg_attr(not(unix), allow(dead_code, unused_imports))]
use std::time::{Duration, Instant};

use crate::autopilotbadge::Badge;
use crate::autopilottestkit::{app_showing, dialog, run, says, Sink};
use crate::paneevents::Kind;
use crew_plugin::ledger::{Ledger, Record};

/// The ledger's rows once `n` have landed (they are written off-thread).
fn rows(path: &std::path::Path, n: usize) -> Vec<Record> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let (r, _) = Ledger::at(path).read();
        if r.len() >= n || Instant::now() > deadline {
            return r;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn the_test_suite_never_writes_the_users_ledger() {
    assert_eq!(crate::app::CrewApp::default().autopilot.ledger, None);
}

#[cfg(unix)]
#[test]
fn an_answer_is_an_event_a_ledger_row_and_a_count_on_the_card() {
    let dir = tempfile::tempdir().unwrap();
    let sink = Sink::default();
    let mut app = app_showing(&dialog("cargo test -p crew-term"), &sink, says("KEYS 1"));
    app.autopilot.ledger = Some(dir.path().join("ledger.jsonl"));
    let uid = app.panes[0].uid;
    run(&mut app, 8);
    let asked = "to run `cargo test -p crew-term`".to_string();
    let did = "pressed 1".to_string();
    let kind = Kind::AutopilotAnswered { asked, did };
    assert!(
        app.pane_notes.contains(&(uid, kind)),
        "{:?}",
        app.pane_notes
    );
    let r = rows(&dir.path().join("ledger.jsonl"), 1);
    assert_eq!(r.len(), 1, "{r:?}");
    assert_eq!(
        (r[0].tool.as_str(), r[0].decision.as_str()),
        ("autopilot:keys", "allow")
    );
    assert_eq!(r[0].requester, format!("autopilot:pane:{uid}"));
    assert!(r[0].note.contains("pressed 1"), "{:?}", r[0].note);
    let badge = Badge {
        answers: 1,
        paused: false,
    };
    assert_eq!(crate::autopilotbadge::of(uid), Some(badge));
}

#[cfg(unix)]
#[test]
fn a_handoff_is_an_event_and_an_ask_row() {
    let dir = tempfile::tempdir().unwrap();
    let sink = Sink::default();
    let mut app = app_showing(&dialog("rm -rf build"), &sink, says("KEYS 1"));
    app.autopilot.ledger = Some(dir.path().join("ledger.jsonl"));
    run(&mut app, 8);
    let handed = app.pane_notes.iter().any(|(_, k)| {
        matches!(k, Kind::AutopilotHandoff { asked, .. } if asked == "to run `rm -rf build`")
    });
    assert!(handed, "{:?}", app.pane_notes);
    let r = rows(&dir.path().join("ledger.jsonl"), 1);
    assert_eq!(r.len(), 1, "{r:?}");
    assert_eq!(
        (r[0].tool.as_str(), r[0].decision.as_str()),
        ("autopilot:handoff", "ask")
    );
}

#[test]
fn words_from_the_screen_are_cleaned_before_they_go_anywhere() {
    let mut app = crate::app::CrewApp::default();
    let dir = tempfile::tempdir().unwrap();
    app.autopilot.ledger = Some(dir.path().join("ledger.jsonl"));
    let evil = "said \u{1b}]52;c;AAAA\u{7}\u{1b}[2J hi".to_string();
    let why = "x".repeat(400);
    app.autopilot_record(
        7,
        "a \u{1b}[31mquestion",
        super::Rec::Answered {
            keys: false,
            did: evil,
        },
    );
    app.autopilot_record(7, "", super::Rec::Handoff { why });
    let text = format!("{:?}", app.pane_notes);
    assert!(
        !text.contains("\\u{1b}") && !text.contains("\\u{7}"),
        "{text}"
    );
    let r = rows(&dir.path().join("ledger.jsonl"), 2);
    assert!(
        r.iter().all(|r| !r.note.chars().any(char::is_control)),
        "{r:?}"
    );
    assert!(
        r.iter().all(|r| r.note.chars().count() <= super::NOTE_MAX),
        "{r:?}"
    );
}

#[cfg(unix)]
#[test]
fn the_log_outlives_the_autopilot_until_the_pane_closes() {
    let sink = Sink::default();
    let mut app = app_showing(&dialog("cargo test -p crew-term"), &sink, says("KEYS 1"));
    let uid = app.panes[0].uid;
    run(&mut app, 8);
    app.autopilot_command("off");
    assert!(app.autopilot.retired[&uid].log.last().is_some());
    assert!(app.tick_autopilot(0), "the badge going is a repaint");
    assert_eq!(
        crate::autopilotbadge::of(uid),
        None,
        "off takes the badge away"
    );
    app.panes.clear();
    app.tick_autopilot(0);
    assert!(
        app.autopilot.retired.is_empty(),
        "a closed pane's journal goes"
    );
}

#[test]
fn one_windows_tick_leaves_another_windows_badges_alone() {
    use crate::autopilotbadge::{of, publish};
    let on = Badge {
        answers: 2,
        paused: false,
    };
    assert!(publish(&[101], vec![(101, on.clone())]));
    assert!(
        !publish(&[202], vec![]),
        "another window with none changes nothing"
    );
    assert_eq!(of(101), Some(on.clone()), "the other window's badge stays");
    assert!(
        !publish(&[101], vec![(101, on)]),
        "the same badge again is no repaint"
    );
    assert!(publish(&[101], vec![]));
    assert_eq!(of(101), None);
}

#[cfg(unix)]
#[test]
fn the_nav_row_says_which_pane_is_on_autopilot() {
    let sink = Sink::default();
    let mut app = app_showing(&dialog("cargo test -p crew-term"), &sink, says("KEYS 1"));
    let plain = app.panes[0].title_text();
    assert_eq!(app.pane_rows()[0].title, plain, "nothing published yet");
    run(&mut app, 8);
    assert_eq!(app.pane_rows()[0].title, format!("auto \u{b7} {plain}"));
    app.autopilot_command("off");
    app.tick_autopilot(0);
    assert_eq!(app.pane_rows()[0].title, plain);
}
