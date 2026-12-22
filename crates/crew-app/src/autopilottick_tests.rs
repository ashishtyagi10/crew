//! Autopilot through the real path: a pty draws an agent's dialog, the app's
//! own `tick_blocked` sees it blocked, and what reaches the pane's program is
//! captured byte for byte, so a guard removed shows up as keys typed.
#![cfg_attr(not(unix), allow(dead_code, unused_imports))]
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use crate::app::CrewApp;
use crate::autopilot::{Decider, AWAY_AFTER_MS};
use crate::autopilottestkit::{app_showing, dialog, run, says, typed, Sink};

/// An app whose one pane shows the dialog for `cmd`, with autopilot on, the
/// person away, and `decider` deciding.
fn app_with(cmd: &str, sink: &Sink, decider: Decider) -> CrewApp {
    app_showing(&dialog(cmd), sink, decider)
}

#[cfg(unix)]
#[test]
fn a_safe_dialog_is_answered_with_the_deciders_keys() {
    let sink = Sink::default();
    let mut app = app_with("cargo test -p crew-term", &sink, says("KEYS 1"));
    run(&mut app, 8);
    assert_eq!(typed(&sink), b"1");
    let ap = app.autopilot.panes.values().next().unwrap();
    assert_eq!(ap.log.last().map(|e| e.did.as_str()), Some("pressed 1"));
}

#[cfg(unix)]
#[test]
fn a_delete_is_left_for_the_person_whatever_the_decider_says() {
    let sink = Sink::default();
    let mut app = app_with("rm -rf build", &sink, says("KEYS 1"));
    run(&mut app, 8);
    assert!(typed(&sink).is_empty(), "autopilot approved a delete");
    let ap = app.autopilot.panes.values().next().unwrap();
    assert!(ap.handed.is_some());
}

#[cfg(unix)]
#[test]
fn nothing_is_answered_while_you_are_at_the_keyboard() {
    let sink = Sink::default();
    let calls = Arc::new(Mutex::new(0));
    let counted = calls.clone();
    let counting: Decider = Arc::new(move |_| {
        *counted.lock().unwrap() += 1;
        "KEYS 1".into()
    });
    let mut app = app_with("cargo test", &sink, counting);
    let start = AWAY_AFTER_MS * 10;
    // One key just before, and none since: not a stale answer, just not away.
    app.last_input_ms = start - 1_000;
    for s in 0..8 {
        let now = start + s * 1_000;
        app.tick_blocked(now);
        std::thread::sleep(Duration::from_millis(30));
    }
    assert!(typed(&sink).is_empty());
    assert_eq!(
        *calls.lock().unwrap(),
        0,
        "a model was asked while you were here"
    );
}

#[cfg(unix)]
#[test]
fn an_answer_is_dropped_when_you_come_back_while_it_is_decided() {
    let sink = Sink::default();
    let (go, wait) = mpsc::channel::<()>();
    let wait = Mutex::new(wait);
    let (started, seen) = mpsc::channel::<()>();
    let started = Mutex::new(started);
    let slow: Decider = Arc::new(move |_| {
        started.lock().unwrap().send(()).unwrap();
        wait.lock().unwrap().recv().unwrap();
        "KEYS 1".into()
    });
    let mut app = app_with("cargo test", &sink, slow);
    let start = AWAY_AFTER_MS * 10;
    let mut now = start;
    while seen.try_recv().is_err() {
        assert!(now < start + 10_000, "no decision started");
        app.tick_blocked(now);
        std::thread::sleep(Duration::from_millis(30));
        now += 1_000;
    }
    app.last_input_ms = now; // you pressed a key mid-decision
    go.send(()).unwrap();
    for _ in 0..4 {
        std::thread::sleep(Duration::from_millis(30));
        now += 1_000;
        app.tick_blocked(now);
    }
    assert!(typed(&sink).is_empty(), "a stale answer was typed");
}

#[cfg(unix)]
#[test]
fn an_always_allow_option_is_left_for_the_person() {
    let sink = Sink::default();
    let mut app = app_with("cargo test", &sink, says("KEYS 2"));
    run(&mut app, 8);
    assert!(
        typed(&sink).is_empty(),
        "autopilot granted a standing permission"
    );
}
