//! A terminal pane made taller by a neighbour closing, through the layout's
//! own call: its text stays put, and the rows it gains are not unread output.
use super::*;
use crate::pane::TermPane;
use crew_term::PtyTerm;
use std::time::{Duration, Instant};

const CELL: (f32, f32) = (8.0, 17.0);

/// A pane `high` px tall over `program`, once `done` is on its screen.
fn pane(high: f32, program: &str, args: &[&str], done: &str) -> Pane {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    let mut p = super::tests::term_pane();
    let grid = p.grid;
    let dir = std::env::temp_dir();
    let pty = PtyTerm::spawn_in(grid, program, &args, Some(&dir)).unwrap();
    if let PaneContent::Terminal(t) = &mut p.content {
        let t: &mut TermPane = t;
        t.input = pty.writer();
        t.pty = pty;
    }
    size(&mut p, high);
    wait(&mut p, done);
    p
}

fn size(p: &mut Pane, high: f32) {
    let rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 480.0,
        h: high,
    };
    relayout_one(p, rect, CELL.0, CELL.1);
}

fn term(p: &mut Pane) -> &mut TermPane {
    match &mut p.content {
        PaneContent::Terminal(t) => t,
        _ => unreachable!(),
    }
}

fn text(p: &mut Pane) -> Vec<String> {
    let (cols, rows) = (p.grid.cols, p.grid.rows);
    let mut out = crate::search::rows_text(&term(p).pty.cells(false), cols, rows, false);
    out.truncate(
        out.iter()
            .rposition(|r| !r.trim().is_empty())
            .map_or(0, |i| i + 1),
    );
    out.iter().map(|r| r.trim_end().to_string()).collect()
}

fn wait(p: &mut Pane, done: &str) {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        let _ = term(p).pty.try_read();
        let now = text(p);
        if now.last().is_some_and(|l| l.contains(done)) {
            return;
        }
        assert!(Instant::now() < until, "no {done:?} in {now:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Sixty lines, cleared the way Ctrl+L clears, and three after them.
const CLEARED: &str = r"seq 60; printf '\033[H\033[2Jone\ntwo\nready'; cat";

/// With the pane's shell under a full-screen program too, whose own screen has
/// no history to count: the mark is the shell's, and is there when it is back.
#[test]
fn a_neighbour_closing_under_a_full_screen_program_leaves_the_mark() {
    let quits = CLEARED.replace(
        "cat",
        r"printf '\033[?1049hvim'; read x; printf '\033[?1049lback'",
    );
    let mut p = pane(600.0, "/bin/sh", &["-c", &quits], "vim");
    let t = term(&mut p);
    t.read_at = t.pty.shell_lines() - 2;
    let _ = t.input.write_all(b"\n");
    for high in [200.0, 900.0] {
        size(&mut p, high);
    }
    wait(&mut p, "readyback");
    let t = term(&mut p);
    assert_eq!(crate::unread::count(t.pty.shell_lines(), t.read_at), 2);
}

/// Nor is a new size a sign of life in a pane that is scrolled back.
#[test]
fn a_neighbour_closing_does_not_look_like_work() {
    let mut p = pane(600.0, "/bin/sh", &["-c", CLEARED], "ready");
    let t = term(&mut p);
    t.pty.scroll(3);
    t.tail.gist.touch(t.pty.lines_seen(), 0);
    size(&mut p, 900.0);
    let t = term(&mut p);
    let late = 1_000_000;
    t.tail.gist.touch(t.pty.lines_seen(), late);
    assert!(!t.tail.gist.moving(late));
}

#[test]
fn a_neighbour_closing_brings_closing_brings_back_no_cleared_lines_and_no_unread_ones() {
    let mut p = pane(600.0, "/bin/sh", &["-c", CLEARED], "ready");
    for unread in [0, 2] {
        let seen = term(&mut p).pty.shell_lines();
        term(&mut p).read_at = seen - unread;
        for high in [200.0, 600.0, 900.0] {
            size(&mut p, high);
            assert_eq!(text(&mut p), ["one", "two", "ready"], "{high} px");
            let t = term(&mut p);
            let n = crate::unread::count(t.pty.shell_lines(), t.read_at);
            assert_eq!(n, unread, "{high} px");
        }
    }
}
