use super::*;
use crate::app::CrewApp;
use crate::pane::TermPane;
use crate::panestate::{detail_of, glyph_of, state_of};
use crew_term::{GridSize, PtyTerm, TermModel};
use std::time::{Duration, Instant};

const GRID: GridSize = GridSize { cols: 60, rows: 10 };

/// A terminal pane running `sh -c script`, read until `ready` holds (or 5 s),
/// with `cmd` set as the poll would (the heuristics need a running command).
pub(crate) fn live(script: &str, ready: impl Fn(&TermPane) -> bool) -> Pane {
    let argv = ["-c".to_string(), script.to_string()];
    live_as("/bin/sh", &argv, ready)
}

/// [`live`], running `program args` instead of `sh -c`.
pub(crate) fn live_as(program: &str, argv: &[String], ready: impl Fn(&TermPane) -> bool) -> Pane {
    let pty = PtyTerm::spawn_in(GRID, program, argv, None).unwrap();
    let input = pty.writer();
    let mut t = TermPane {
        pty,
        input,
        cmd: Some("sh".into()),
        cmd_since: None,
        tail: Default::default(),
        read_at: 0,
        spans: Default::default(),
        trail: Default::default(),
        find: None,
        copy: None,
        claude_file: None,
        images: Default::default(),
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    while !ready(&t) && Instant::now() < deadline {
        t.pty.try_read();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        ready(&t),
        "the pane never got ready for: {program} {argv:?}"
    );
    crate::testpane::blank(PaneContent::Terminal(Box::new(t)), GRID)
}

fn term(p: &mut Pane) -> &mut TermPane {
    match &mut p.content {
        PaneContent::Terminal(t) => t,
        _ => unreachable!(),
    }
}

pub(crate) fn screen_has(t: &TermPane, text: &str) -> bool {
    let rows = crate::search::rows_text(&t.pty.cells(false), GRID.cols, GRID.rows, false);
    rows.iter().any(|r| r.contains(text))
}

pub(crate) const QUESTION: &str = "printf 'Do you want to proceed? (y/n)\\n'";

/// An app whose only other pane is focused, holding `p`; ticked until the
/// question has been on screen long enough to count.
pub(crate) fn ticked(p: Pane) -> CrewApp {
    let mut app = CrewApp::default();
    let far = crate::farpane::FarPane::new(std::env::temp_dir());
    let mut far = crate::testpane::blank(PaneContent::Far(far), GRID);
    far.zoom = Some(false); // docked, as in `blocked_tests`
    far.born_ms = 1;
    app.panes.push(far);
    app.panes.push(Pane { born_ms: 2, ..p });
    app.last_input_ms = 0;
    app.tick_blocked(1_000);
    app.tick_blocked(10_000);
    app
}

/// The seam, both halves: the same question on screen is "waiting" (and
/// takes the focus) with no record, and "working" (and leaves the focus
/// alone) when the program said `working`.
#[cfg(unix)]
#[test]
fn a_record_beats_the_screen_and_the_auto_focus() {
    let plain = live(&format!("{QUESTION}; sleep 30"), |t| {
        screen_has(t, "proceed?")
    });
    let app = ticked(plain);
    assert_eq!(state_of(&app.panes[1], 10_000), EntryState::Waiting);
    assert_eq!(app.focused, 1, "the fixture's question must take the focus");

    let said = format!("{QUESTION}; printf '\\033]7501;state=working\\007'; sleep 30");
    let said = live(&said, |t| {
        screen_has(t, "proceed?") && !t.pty.status().is_empty()
    });
    let app = ticked(said);
    assert_eq!(state_of(&app.panes[1], 10_000), EntryState::Working);
    assert_eq!(app.focused, 0, "a working program is not waiting for you");
}

/// A `blocked` record is waiting with no question on screen, and auto-focuses.
#[cfg(unix)]
#[test]
fn a_blocked_record_waits_and_takes_the_focus() {
    let script =
        "printf '\\033]7501;state=blocked:kind=permission:msg=UnVuIHJtPw==\\007'; sleep 30";
    let p = live(script, |t| !t.pty.status().is_empty());
    let app = ticked(p);
    let p = &app.panes[1];
    assert_eq!(state_of(p, 10_000), EntryState::Waiting);
    assert_eq!(app.focused, 1);
    assert_eq!(glyph_of(p), '⚑');
    assert_eq!(detail_of(p).as_deref(), Some("Run rm?"));
}

/// OSC 9;4 stops implying working once a 7501 report was seen, even after
/// the report was cleared: no record, progress set, still not working.
#[cfg(unix)]
#[test]
fn progress_alone_stops_meaning_working_after_a_report() {
    let busy = "printf '\\033]9;4;3\\007'; sleep 30";
    let p = live(busy, |t| t.pty.progress().is_some());
    assert_eq!(
        state_of(&p, 0),
        EntryState::Working,
        "the fixture: 9;4 alone works"
    );

    let script = "printf '\\033]9;4;3\\007\\033]7501;state=idle\\007\\033]7501;state=clear\\007\\033]9;4;3\\007'; sleep 30";
    let p = live(script, |t| {
        t.pty.status().seen() && t.pty.progress().is_some()
    });
    assert!(
        crate::panerecord::of(&p).is_none(),
        "the report was cleared"
    );
    assert_eq!(state_of(&p, 0), EntryState::Idle);
}

/// The program ending (the shell has the pane back) drops what it said it
/// was doing, and keeps what it finished.
#[cfg(unix)]
#[test]
fn the_shell_getting_the_pane_back_drops_working() {
    let script =
        "printf '\\033]7501;state=working\\007\\033]7501;state=done:id=t:app=codex\\007'; sleep 30";
    let mut p = live(script, |t| t.pty.status().iter().count() == 2);
    term(&mut p).shell_back(0, 0);
    assert_eq!(state_of(&p, 0), EntryState::Done);
    assert_eq!(glyph_of(&p), '◎', "the record's app names the program");
}

/// A key in the focused pane acknowledges its `done`; typing in the input
/// bar does not.
#[cfg(unix)]
#[test]
fn a_key_in_the_pane_acknowledges_done() {
    let script = "printf '\\033]7501;state=done\\007'; sleep 30";
    let p = live(script, |t| !t.pty.status().is_empty());
    let mut app = CrewApp {
        panes: vec![p],
        ..Default::default()
    };
    app.input.focused = true;
    acknowledge(&mut app);
    assert_eq!(state_of(&app.panes[0], 0), EntryState::Done);
    app.input.focused = false;
    acknowledge(&mut app);
    assert_eq!(state_of(&app.panes[0], 0), EntryState::Idle);
}

#[test]
fn shown_text_loses_bidi_and_invisible_characters() {
    assert_eq!(shown("a\u{202E}b\u{200B}c\u{2066}d\ne"), "abcd e");
    assert_eq!(shown("  \u{FEFF} "), "");
}

/// `crew pane ls` says what the nav says: a blocked program is `waiting`,
/// not the `busy` its running command alone would make it.
#[cfg(unix)]
#[test]
fn the_roster_shows_the_records_state() {
    let script = "printf '\\033]7501;state=blocked\\007'; sleep 30";
    let p = live(script, |t| !t.pty.status().is_empty());
    let card = crate::panes_roster::card_for(0, &p, &Default::default());
    assert_eq!(card.state.as_deref(), Some("waiting"));
    let row = crate::askrender::render_roster(&[card]);
    let cols: Vec<&str> = row.lines().nth(1).unwrap().split_whitespace().collect();
    assert_eq!(cols.get(5), Some(&"waiting"), "{row}");
}
