//! The shell back, on a real pty: a program left SGR mouse reporting on.
use std::io::Write;
use std::time::{Duration, Instant};

use crate::pane::TermPane;
use crew_term::{GridSize, PtyTerm};

#[test]
fn the_shell_back_clears_the_mouse_a_dead_program_left_on() {
    let pty = PtyTerm::spawn(GridSize { cols: 40, rows: 6 }, "sh").unwrap();
    let input = pty.writer();
    let mut t = TermPane {
        pty,
        input,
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
    };
    let mut w = t.pty.writer();
    w.write_all(b"printf '\\033[?1000h\\033[?1006h'\n").unwrap();
    w.flush().unwrap();
    let until = Instant::now() + Duration::from_secs(5);
    while !t.pty.input_modes().mouse && Instant::now() < until {
        t.pty.try_read();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(t.pty.input_modes().mouse, "the program turned it on");
    t.spans.started("printf".into(), 0, 1);
    t.shell_back(5);
    let m = t.pty.input_modes();
    assert!(!m.mouse && !m.sgr_mouse, "{m:?}");
    // The wheel scrolls crew's history again instead of typing a report.
    assert_eq!(crate::altscroll::wheel_bytes(&m, 3, (1, 1), 0), None);
}

/// `exec fish`: a shell that sends no marks took over one whose `C` nothing
/// will ever close. That mark is the first command's, not everyone's after it.
#[cfg(unix)]
#[test]
fn a_start_mark_is_one_commands_only() {
    use crew_term::TermModel;
    let mut app = crate::fixwithsmith::tests::bare_app();
    let crate::pane::PaneContent::Terminal(t) = &mut app.panes[0].content else {
        unreachable!()
    };
    t.pty.feed(b"$ exec fish\r\n\x1b]133;C\x07> ");
    for (n, word) in ["one", "two", "three"].iter().enumerate() {
        t.pty.feed(b"run\r\n");
        t.command_started(format!("run{n}"), 0);
        t.pty.feed(format!("{word}\r\n> ").as_bytes());
        t.shell_back(1);
    }
    let from: Vec<usize> = t.spans.recent().map(|s| s.from).collect();
    assert_eq!(from, [6, 4, 1]);
    let last = t.spans.recent().next().unwrap().clone();
    assert_eq!(t.span_text(&last).as_deref(), Some("three"));
}

/// A command started from the prompt drops the last program's `done`, so
/// the new program's question reads as Waiting; one program handing the
/// foreground to another keeps it. Both halves, on the same fixture.
#[cfg(unix)]
#[test]
fn a_command_from_the_prompt_drops_a_stale_done() {
    use crate::panerecord::tests::{live, screen_has, ticked, QUESTION};
    use crate::panestate::{state_of, EntryState};
    let script = format!("printf '\\033]7501;id=crew.run:state=done\\007'; {QUESTION}; sleep 30");
    for (before, want) in [
        (None, EntryState::Waiting),
        (Some("claude"), EntryState::Done),
    ] {
        let mut p = live(&script, |t| {
            !t.pty.status().is_empty() && screen_has(t, "proceed?")
        });
        let crate::pane::PaneContent::Terminal(t) = &mut p.content else {
            unreachable!()
        };
        t.cmd = before.map(str::to_string);
        t.command_started("next".into(), 1);
        t.cmd = Some("next".into()); // as the poll does next
        let app = ticked(p);
        assert_eq!(state_of(&app.panes[1], 10_000), want, "from {before:?}");
    }
}
