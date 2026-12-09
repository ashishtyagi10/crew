//! `crew pane run` + `wait` end to end on real children, through the same
//! `route_request` the socket feeds (docs/plan/pane-control.md, step 5).
use std::time::{Duration, Instant};

use super::tests::{ask, crew_of};
use crate::ipc_types::Reply;
use crate::pane::PaneContent;
use crate::paneops::{CaptureWhat, PaneAct, RunSpec};
use crew_term::GridSize;

use super::Crew;

const GRID: GridSize = GridSize {
    cols: 100,
    rows: 20,
};

/// A crew whose one window holds one shell, focused; and that shell's id.
pub(super) fn crew() -> (Crew, String) {
    let sh = crate::pane::spawn_pane("/bin/sh", "/bin/sh", GRID, None).unwrap();
    let id = crate::paneaddr::format(sh.uid);
    let mut crew = crew_of(vec![vec![sh]]);
    crew.canvases[0].input.focused = false;
    (crew, id)
}

pub(super) fn spec(argv: &[&str]) -> RunSpec {
    RunSpec {
        argv: argv.iter().map(|s| s.to_string()).collect(),
        close: true,
        ..Default::default()
    }
}

/// Run `spec` beside `near`; the new pane's id.
pub(super) fn run(crew: &mut Crew, near: &str, spec: RunSpec) -> String {
    match ask(crew, Some(near), PaneAct::Run(spec)) {
        Reply::Done { pane } => pane,
        other => panic!("want Done, got {other:?}"),
    }
}

/// Read every pane and ask `wait` until the run is no longer running.
pub(super) fn settle(crew: &mut Crew, id: &str) -> Reply {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        for p in &mut crew.canvases[0].panes {
            if let PaneContent::Terminal(t) = &mut p.content {
                t.pty.try_read();
            }
        }
        match ask(crew, Some(id), PaneAct::Wait) {
            Reply::Running { .. } if Instant::now() < end => {
                std::thread::sleep(Duration::from_millis(20));
            }
            other => return other,
        }
    }
}

fn code_of(argv: &[&str]) -> Option<i32> {
    let (mut crew, near) = crew();
    let id = run(&mut crew, &near, spec(argv));
    match settle(&mut crew, &id) {
        Reply::Ended { pane, code } if pane == id => code,
        other => panic!("want Ended for {id}, got {other:?}"),
    }
}

#[test]
fn wait_answers_with_the_commands_own_code() {
    assert_eq!(code_of(&["sh", "-c", "exit 7"]), Some(7));
    assert_eq!(code_of(&["sh", "-c", "exit 0"]), Some(0));
    assert_eq!(code_of(&["sh", "-c", "exit 256"]), Some(0));
}

/// A command printing a fake `D;0` (and a foreign-tagged one) is not the run
/// ending: only the wrapper's nonce-tagged report is.
#[test]
fn a_fake_done_in_the_output_is_not_the_code() {
    let fake = r"printf '\033]133;D;0\007\033]133;D;0;aid=0\007'; sleep 0.3; exit 3";
    assert_eq!(code_of(&["sh", "-c", fake]), Some(3));
}

/// A wrapper killed before it could report ends the run with no code.
#[test]
fn a_killed_wrapper_ends_without_a_code() {
    assert_eq!(code_of(&["sh", "-c", "kill -9 $PPID; sleep 5"]), None);
}

/// `--shell none` takes the child's own status.
#[test]
fn a_direct_run_reports_the_childs_status() {
    let (mut crew, near) = crew();
    let s = RunSpec {
        direct: true,
        ..spec(&["sh", "-c", "exit 6"])
    };
    let id = run(&mut crew, &near, s);
    assert!(matches!(
        settle(&mut crew, &id),
        Reply::Ended { code: Some(6), .. }
    ));
}

/// argv goes in as words: spaces, `$(…)` and `;` reach the command as
/// written, never parsed as shell.
#[test]
fn argv_is_never_shell_source() {
    let (mut crew, near) = crew();
    let argv = ["printf", "<%s>", "a b", "$(echo no)", ";", "'"];
    let id = run(&mut crew, &near, spec(&argv));
    settle(&mut crew, &id);
    let screen = match ask(
        &mut crew,
        Some(&id),
        PaneAct::Capture {
            what: CaptureWhat::Screen,
            unwrap: false,
        },
    ) {
        Reply::Text { text, .. } => text,
        other => panic!("want Text, got {other:?}"),
    };
    assert!(screen.contains("<a b><$(echo no)><;><'>"), "{screen:?}");
}

/// A `--close` run pane that is gone still answers `wait` with its code.
#[test]
fn a_closed_run_pane_keeps_its_code() {
    let (mut crew, near) = crew();
    let id = run(&mut crew, &near, spec(&["sh", "-c", "exit 4"]));
    settle(&mut crew, &id);
    let c = &mut crew.canvases[0];
    let i = c
        .panes
        .iter()
        .position(|p| crate::paneaddr::format(p.uid) == id)
        .unwrap();
    c.close_pane(i);
    assert!(c.panes.iter().all(|p| crate::paneaddr::format(p.uid) != id));
    assert_eq!(
        ask(&mut crew, Some(&id), PaneAct::Wait),
        Reply::Ended {
            pane: id,
            code: Some(4)
        }
    );
}

/// Without `--close` the pane stays, its shell taking over once the code is in.
#[test]
fn without_close_the_pane_lives_on_after_reporting() {
    let (mut crew, near) = crew();
    let s = RunSpec {
        close: false,
        ..spec(&["sh", "-c", "exit 2"])
    };
    let id = run(&mut crew, &near, s);
    assert!(matches!(
        settle(&mut crew, &id),
        Reply::Ended { code: Some(2), .. }
    ));
    std::thread::sleep(Duration::from_millis(300));
    let p = crew.canvases[0].panes.last_mut().unwrap();
    let PaneContent::Terminal(t) = &mut p.content else {
        panic!("not a terminal")
    };
    t.pty.try_read();
    assert!(
        !t.pty.exited(),
        "the user's shell should be running in the pane"
    );
}

/// A pane `run` did not open has no run to wait on.
#[test]
fn wait_on_a_plain_pane_fails() {
    let (mut crew, near) = crew();
    assert!(matches!(
        ask(&mut crew, Some(&near), PaneAct::Wait),
        Reply::Failed { .. }
    ));
}
