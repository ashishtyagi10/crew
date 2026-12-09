//! What a run pane's wrapper tells crew when its command ends (OSC 7501
//! under `crew.run`, docs/plan/pane-control.md step 9), on real children.
use super::run_tests::{crew, run, settle, spec};
use super::tests::ask;
use super::Crew;
use crate::ipc_types::Reply;
use crate::pane::PaneContent;
use crate::paneops::PaneAct;
use crate::panerun::RUN_ID;
use crew_term::ProgState;

/// The wrapper's record in pane `id`, if any.
fn said(crew: &Crew, id: &str) -> Option<ProgState> {
    let p = crew.canvases[0]
        .panes
        .iter()
        .find(|p| crate::paneaddr::format(p.uid) == id)
        .expect("the run pane");
    match &p.content {
        PaneContent::Terminal(t) => t.pty.status().get(RUN_ID).map(|r| r.state),
        _ => None,
    }
}

/// Run `sh -c script` to its end: its exit code and what the wrapper said.
fn ended(script: &str) -> (Option<i32>, Option<ProgState>) {
    let (mut crew, near) = crew();
    let id = run(&mut crew, &near, spec(&["sh", "-c", script]));
    let code = match settle(&mut crew, &id) {
        Reply::Ended { code, .. } => code,
        other => panic!("want Ended, got {other:?}"),
    };
    (code, said(&crew, &id))
}

/// 0 is `done`, any other code `error` (and `wait` still has the code);
/// Ctrl+C's 130 says nothing, since `idle` would never be dropped.
#[test]
fn the_wrapper_says_how_the_command_ended() {
    assert_eq!(ended("exit 0"), (Some(0), Some(ProgState::Done)));
    assert_eq!(ended("exit 7"), (Some(7), Some(ProgState::Error)));
    assert_eq!(ended("exit 130"), (Some(130), None));
}

/// Typing into a finished run pane through `crew pane send`/`keys` is
/// coming back to it: the `done` goes, so the next program there is read
/// off its own screen and not pinned to "done".
#[test]
fn send_and_keys_acknowledge_a_finished_run() {
    for act in [
        PaneAct::Send {
            text: "true".into(),
            submit: false,
        },
        PaneAct::Keys {
            keys: vec!["ctrl+u".into()],
        },
    ] {
        let (mut crew, near) = crew();
        let s = crate::paneops::RunSpec {
            close: false,
            ..spec(&["true"])
        };
        let id = run(&mut crew, &near, s);
        settle(&mut crew, &id);
        assert_eq!(said(&crew, &id), Some(ProgState::Done), "the fixture");
        assert!(matches!(ask(&mut crew, Some(&id), act), Reply::Done { .. }));
        assert_eq!(said(&crew, &id), None);
    }
}
