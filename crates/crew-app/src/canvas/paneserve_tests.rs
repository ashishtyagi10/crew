//! Finding a pane for `crew pane` across windows, and the acts end to end on a
//! real shell, through the same `route_request` the socket feeds.
use super::*;
use crate::app::CrewApp;
use crate::ipc_types::Request;
use crate::pane::{Pane, PaneContent};
use crew_term::GridSize;

fn named(name: &str, label: Option<&str>) -> Pane {
    Pane {
        name: (!name.is_empty()).then(|| name.to_string()),
        label: label.map(str::to_string),
        ..crate::testpane::blank(
            PaneContent::Far(crate::farpane::FarPane::new(std::env::temp_dir())),
            GridSize { cols: 80, rows: 24 },
        )
    }
}

pub(crate) fn crew_of(windows: Vec<Vec<Pane>>) -> Crew {
    let mut it = windows.into_iter();
    let first = CrewApp {
        panes: it.next().unwrap_or_default(),
        ..Default::default()
    };
    let mut crew = Crew::new(first);
    for panes in it {
        crew.canvases.push(CrewApp {
            panes,
            ..Default::default()
        });
    }
    crew
}

/// An exact label in the second window beats a case-only one in the first:
/// each kind of match searches every window before the next kind is tried.
#[test]
fn an_exact_name_in_a_later_window_beats_a_case_match_in_the_first() {
    let crew = crew_of(vec![
        vec![named("Tests", None)],
        vec![named("other", None), named("tests", None)],
    ]);
    assert_eq!(crew.locate(Some("tests")), Ok((1, 1)));
}

/// Two windows each with a `build` pane: refused, naming both ids.
#[test]
fn a_name_two_windows_share_is_refused_with_both_ids() {
    let (a, b) = (named("build", None), named("", Some("build")));
    let ids = vec![
        crate::paneaddr::format(a.uid),
        crate::paneaddr::format(b.uid),
    ];
    let crew = crew_of(vec![vec![a], vec![b]]);
    match crew.locate(Some("build")) {
        Err(Reply::NoPane { candidates, .. }) => assert_eq!(candidates, ids),
        other => panic!("want NoPane, got {other:?}"),
    }
}

/// No address is the focused pane of the window last used; `w1p0` looks
/// only in window 1; a uid is found wherever it is.
#[test]
fn no_address_is_the_focused_pane_and_prefixes_pick_a_window() {
    let far = named("far", None);
    let uid = crate::paneaddr::format(far.uid);
    let mut crew = crew_of(vec![vec![named("a", None)], vec![named("b", None), far]]);
    crew.active = 1;
    crew.canvases[1].focused = 1;
    assert_eq!(crew.locate(None), Ok((1, 1)));
    assert_eq!(crew.locate(Some("w1p0")), Ok((1, 0)));
    assert_eq!(crew.locate(Some(&uid)), Ok((1, 1)));
    assert!(matches!(
        crew.locate(Some("nope")),
        Err(Reply::NoPane { .. })
    ));
}

/// Send one request through the real route and take its reply.
pub(crate) fn ask(crew: &mut Crew, pane: Option<&str>, act: PaneAct) -> Reply {
    let (tx, rx) = std::sync::mpsc::channel();
    let req = Request::Pane {
        v: crate::ipc_types::PROTOCOL_V,
        pane: pane.map(str::to_string),
        act,
    };
    crew.route_request(req, tx, 0);
    rx.try_recv().expect("a reply, at once")
}

/// A non-terminal pane cannot be typed into.
#[test]
fn a_far_pane_cannot_be_typed_into() {
    let mut crew = crew_of(vec![vec![named("far", None)]]);
    let send = PaneAct::Send {
        text: "x".into(),
        submit: false,
    };
    assert!(matches!(
        ask(&mut crew, Some("far"), send),
        Reply::Failed { .. }
    ));
}
