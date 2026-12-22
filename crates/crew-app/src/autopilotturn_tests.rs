//! The end of a turn, through the real path: an agent sits at its idle
//! prompt, and autopilot types the next instruction, or hands off.
#![cfg_attr(not(unix), allow(dead_code, unused_imports))]
use crate::autopilottestkit::{app_showing, run, says, typed, Sink};

/// Claude Code at its idle prompt: the turn is over.
const IDLE: &str = "printf '\u{23fa} All 12 tests pass.\\r\\n\\r\\n> \\r\\n  ? for shortcuts\\r\\n\\033]2;asked\\007'; sleep 30";

#[cfg(unix)]
#[test]
fn an_idle_agent_gets_the_next_instruction() {
    let sink = Sink::default();
    let mut app = app_showing(
        IDLE,
        &sink,
        says("SAY now run clippy and fix what it finds"),
    );
    run(&mut app, 9);
    assert_eq!(typed(&sink), b"now run clippy and fix what it finds\r");
    let ap = app.autopilot.panes.values().next().unwrap();
    assert!(
        !ap.worked,
        "it waits for the agent to work before the next one"
    );
}

#[cfg(unix)]
#[test]
fn one_instruction_per_turn() {
    let sink = Sink::default();
    let mut app = app_showing(IDLE, &sink, says("SAY go on"));
    run(&mut app, 12);
    assert_eq!(
        typed(&sink),
        b"go on\r",
        "a second instruction before any work"
    );
}

#[cfg(unix)]
#[test]
fn done_turns_autopilot_off() {
    let sink = Sink::default();
    let mut app = app_showing(IDLE, &sink, says("DONE all tests pass"));
    run(&mut app, 9);
    assert!(typed(&sink).is_empty());
    assert!(
        app.autopilot.panes.is_empty(),
        "autopilot stayed on after DONE"
    );
}

#[cfg(unix)]
#[test]
fn keys_at_an_idle_prompt_go_to_the_person() {
    let sink = Sink::default();
    let mut app = app_showing(IDLE, &sink, says("KEYS enter"));
    run(&mut app, 9);
    assert!(typed(&sink).is_empty());
}

#[cfg(unix)]
#[test]
fn a_program_that_is_not_an_agent_is_never_instructed() {
    let sink = Sink::default();
    let mut app = app_showing(IDLE, &sink, says("SAY :wq"));
    let crate::pane::PaneContent::Terminal(t) = &mut app.panes[0].content else {
        unreachable!()
    };
    t.cmd = Some("vim".into());
    run(&mut app, 9);
    assert!(typed(&sink).is_empty(), "autopilot typed into vim");
}

#[cfg(unix)]
#[test]
fn a_turn_is_over_only_once_the_screen_has_held_still() {
    let sink = Sink::default();
    let mut app = app_showing(IDLE, &sink, says("SAY go on"));
    // Six ticks: the gist reads Idle after ~3 s, but the screen has to hold
    // still TURN_QUIET_MS (5 s) before a decision starts, so none lands yet.
    run(&mut app, 6);
    assert!(
        typed(&sink).is_empty(),
        "instructed before the screen settled"
    );
}

/// Claude Code's prompt box holding `text`, as the program drew it.
fn holding(text: &str) -> String {
    format!("printf '\u{23fa} Done.\\r\\n\\r\\n\u{276f} {text}\\r\\n  manual mode on\\r\\n\\033]2;asked\\007'; sleep 30")
}

#[cfg(unix)]
#[test]
fn a_draft_you_left_at_the_prompt_is_never_sent() {
    let sink = Sink::default();
    let mut app = app_showing(&holding("delete everything in"), &sink, says("SAY src"));
    run(&mut app, 9);
    assert!(
        typed(&sink).is_empty(),
        "it was joined to the draft and sent"
    );
    let ap = app.autopilot.panes.values().next().unwrap();
    assert!(ap.handed.is_some(), "and the person is told");
}

/// The agent's own suggestion (faint, the cursor on its first letter) goes
/// at the first key typed, so it does not stop the next instruction.
#[cfg(unix)]
#[test]
fn a_faint_suggestion_is_not_a_draft() {
    let sink = Sink::default();
    let ghost = holding("\\033[7mr\\033[0m\\033[2mun the tests\\033[0m");
    let mut app = app_showing(&ghost, &sink, says("SAY go on"));
    run(&mut app, 9);
    assert_eq!(typed(&sink), b"go on\r");
}

/// A turn that starts and ends between two looks is still a turn: the
/// agent answers at once, is never seen working, and gets its next step.
#[cfg(unix)]
#[test]
fn a_turn_too_fast_to_be_seen_still_ends() {
    use std::time::{Duration, Instant};
    let sink = Sink::default();
    let answer =
        "read x; printf '\u{23fa} Ready.\\r\\n\\r\\n> \\r\\n\\033]2;answered\\007'; sleep 30";
    let fast = IDLE.replace("sleep 30", answer);
    let mut app = app_showing(&fast, &sink, says("SAY go on"));
    let mut now = crate::autopilot::AWAY_AFTER_MS * 10;
    let mut tick = |app: &mut crate::app::CrewApp, n: u64| {
        for _ in 0..n {
            now += 1_000;
            app.tick_blocked(now);
            std::thread::sleep(Duration::from_millis(30));
        }
    };
    tick(&mut app, 12);
    assert_eq!(typed(&sink), b"go on\r");
    // The agent gets the line (the sink kept it from the pty) and answers.
    let crate::pane::PaneContent::Terminal(t) = &mut app.panes[0].content else {
        unreachable!()
    };
    std::io::Write::write_all(&mut t.pty.writer(), b"go on\r").unwrap();
    let deadline = Instant::now() + Duration::from_secs(8);
    while t.pty.title() != "answered" {
        assert!(Instant::now() < deadline, "it never answered");
        t.pty.try_read();
        std::thread::sleep(Duration::from_millis(10));
    }
    tick(&mut app, 12);
    assert_eq!(typed(&sink), b"go on\rgo on\r");
}
