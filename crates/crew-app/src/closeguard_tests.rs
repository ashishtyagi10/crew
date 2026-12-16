use super::*;
use crate::app::tests::tests_chat_pane;

fn t0() -> Instant {
    Instant::now()
}

#[test]
fn idle_pane_closes() {
    assert_eq!(close_decision(false, None, 7, t0()), CloseCall::Close);
}

#[test]
fn busy_first_request_arms() {
    assert_eq!(close_decision(true, None, 7, t0()), CloseCall::Arm);
}

#[test]
fn busy_second_request_in_window_closes() {
    let now = t0();
    assert_eq!(
        close_decision(true, Some((7, now)), 7, now),
        CloseCall::Close
    );
}

#[test]
fn an_expired_arm_rearms() {
    let now = t0();
    let stale = now - CLOSE_WINDOW - Duration::from_millis(1);
    assert_eq!(
        close_decision(true, Some((7, stale)), 7, now),
        CloseCall::Arm
    );
}

#[test]
fn a_different_pane_rearms() {
    let now = t0();
    assert_eq!(close_decision(true, Some((8, now)), 7, now), CloseCall::Arm);
}

#[test]
fn prompt_names_what_is_at_stake() {
    assert_eq!(
        close_prompt("cargo", false),
        "close again to stop cargo — it's still running"
    );
    assert_eq!(
        close_prompt("smith", true),
        "close again to stop smith — it's working"
    );
}

/// A busy chat pane (an unanswered send) through the real Cmd+W chord.
fn busy_chat_app() -> CrewApp {
    let mut app = CrewApp::default();
    let mut p = tests_chat_pane();
    if let PaneContent::Chat(c) = &mut p.content {
        c.awaiting = true;
        c.connected = true;
    }
    app.panes.push(p);
    app
}

fn status(app: &CrewApp) -> String {
    app.status
        .as_ref()
        .map(|(s, _)| s.clone())
        .unwrap_or_default()
}

#[test]
fn chord_on_a_busy_chat_asks_then_closes() {
    let _g = crate::app::theme_test_guard();
    let mut app = busy_chat_app();
    assert!(!app.handle_super_chord("w"));
    assert_eq!(app.panes.len(), 1, "first Cmd+W only arms");
    assert_eq!(status(&app), "close again to stop smith — it's working");
    assert!(!app.handle_super_chord("w"));
    assert!(app.panes.is_empty(), "second Cmd+W closes");
    assert!(app.close_armed.is_none());
}

#[test]
fn an_idle_chat_closes_at_once() {
    let _g = crate::app::theme_test_guard();
    let mut app = CrewApp::default();
    app.panes.push(tests_chat_pane());
    app.handle_super_chord("w");
    assert!(app.panes.is_empty());
}

#[test]
fn the_setting_off_closes_a_busy_pane_at_once() {
    let _g = crate::app::theme_test_guard();
    let mut app = busy_chat_app();
    app.config.confirm_close = false;
    app.request_close(0);
    assert!(app.panes.is_empty());
}

#[test]
fn closing_a_second_busy_pane_rearms_for_it() {
    let _g = crate::app::theme_test_guard();
    let mut app = busy_chat_app();
    // Same birth millisecond, as a session restore spawns them.
    let mut b = tests_chat_pane();
    b.born_ms = app.panes[0].born_ms;
    if let PaneContent::Chat(c) = &mut b.content {
        c.awaiting = true;
        c.connected = true;
    }
    app.panes.push(b);
    app.request_close(0);
    app.request_close(1);
    assert_eq!(app.panes.len(), 2, "pane 1's press did not confirm pane 0");
    app.request_close(1);
    assert_eq!(app.panes.len(), 1);
}

#[test]
fn a_chat_whose_broker_dropped_closes_at_once() {
    let _g = crate::app::theme_test_guard();
    let mut app = busy_chat_app();
    if let PaneContent::Chat(c) = &mut app.panes[0].content {
        c.connected = false;
    }
    app.request_close(0);
    assert!(
        app.panes.is_empty(),
        "nothing is working, so nothing to confirm"
    );
}

/// A pty whose program IS the pane's process (no foreground child) is idle.
#[cfg(unix)]
#[test]
fn a_terminal_with_no_foreground_program_closes_at_once() {
    use crate::pane::TermPane;
    use crew_term::{GridSize, PtyTerm};
    let _g = crate::app::theme_test_guard();
    let grid = GridSize { cols: 30, rows: 6 };
    let pty = PtyTerm::spawn_in(grid, "/bin/cat", &[], Some(&std::env::temp_dir())).unwrap();
    let mut p = tests_chat_pane();
    p.grid = grid;
    p.content = PaneContent::Terminal(Box::new(TermPane {
        pty,
        input: Box::new(std::io::sink()),
        cmd: None,
        cmd_since: None,
        tail: Default::default(),
        read_at: 0,
        spans: Default::default(),
        trail: Default::default(),
        find: None,
        copy: None,
        claude_file: None,
        images: Default::default(),
    }));
    let mut app = CrewApp::default();
    app.panes.push(p);
    assert!(app.busy_what(0).is_none());
    app.handle_super_chord("w");
    assert!(app.panes.is_empty());
}
