//! A `crew pane run` pane's code read from a real child (docs/plan/pane-control.md,
//! D4): the nonce-tagged report, never a fake or foreign `D`; or the child's
//! own exit status.
#![cfg(unix)]
use std::time::{Duration, Instant};

use crew_term::{GridSize, PtyTerm, RunState, ShellMark};

const GRID: GridSize = GridSize { cols: 80, rows: 10 };

fn sh(script: &str) -> PtyTerm {
    PtyTerm::spawn_args(GRID, "/bin/sh", &["-c".into(), script.into()]).unwrap()
}

/// Read until the run ends; the marks other readers saw on the way.
fn settle(t: &mut PtyTerm) -> (RunState, Vec<ShellMark>) {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut marks = Vec::new();
    loop {
        t.try_read();
        marks.extend(t.take_shell());
        match t.run_state() {
            Some(RunState::Running) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Some(s) => return (s, marks),
            None => panic!("not a run pane"),
        }
    }
}

#[test]
fn the_tagged_report_wins_over_fake_and_foreign_dones() {
    let mut t = sh(
        r"printf '\033]133;D;0\007\033]133;D;1;aid=other\007'; printf '\033]133;D;3;aid=n1\007'; sleep 1",
    );
    t.watch_run("n1".into());
    let (state, marks) = settle(&mut t);
    assert_eq!(state, RunState::Ended(Some(3)));
    // The fake and the foreign Done still reach the shell-mark readers; the
    // run's own report does not.
    assert_eq!(
        marks,
        vec![ShellMark::Done(Some(0)), ShellMark::Done(Some(1))]
    );
}

#[test]
fn a_tagged_run_whose_program_ends_unreported_ends_without_a_code() {
    let mut t = sh("exit 9");
    t.watch_run("n2".into());
    assert_eq!(settle(&mut t).0, RunState::Ended(None));
}

#[test]
fn an_unwrapped_run_ends_with_the_childs_status() {
    let mut t = sh("exit 7");
    t.watch_exit();
    assert_eq!(settle(&mut t).0, RunState::Ended(Some(7)));
    // And keeps saying so.
    assert_eq!(t.run_state(), Some(RunState::Ended(Some(7))));
}

#[test]
fn a_pane_that_is_not_a_run_has_no_state() {
    let mut t = sh("exit 0");
    assert_eq!(t.run_state(), None);
}
