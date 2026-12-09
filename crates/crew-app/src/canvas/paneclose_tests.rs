//! `crew pane close` and `focus` through the real route.
use crate::canvas::paneserve::tests::{ask, crew_of};
use crate::ipc_types::Reply;
use crate::pane::{Pane, PaneContent};
use crate::paneops::PaneAct;
use crew_term::GridSize;

fn far() -> Pane {
    crate::testpane::blank(
        PaneContent::Far(crate::farpane::FarPane::new(std::env::temp_dir())),
        GridSize { cols: 80, rows: 24 },
    )
}

fn uids(c: &crate::app::CrewApp) -> Vec<u32> {
    c.panes.iter().map(|p| p.uid).collect()
}

/// Close the pane asked for, and `also`.
fn close(also: &[&str]) -> PaneAct {
    PaneAct::Close {
        also: also.iter().map(|s| s.to_string()).collect(),
    }
}

/// `close p0 p1` closes the first two panes, not the first and the third:
/// every address is found before anything closes and shifts positions.
#[test]
fn every_pane_is_found_before_any_closes() {
    let (a, b, c) = (far(), far(), far());
    let keep = c.uid;
    let mut crew = crew_of(vec![vec![a, b, c]]);
    let got = ask(&mut crew, Some("p0"), close(&["p1"]));
    assert!(matches!(got, Reply::Done { .. }), "{got:?}");
    assert_eq!(uids(&crew.canvases[0]), [keep]);
}

/// One address that names nothing closes nothing at all.
#[test]
fn a_missing_pane_closes_none() {
    let (a, b) = (far(), far());
    let all = vec![a.uid, b.uid];
    let mut crew = crew_of(vec![vec![a, b]]);
    let got = ask(&mut crew, Some("p0"), close(&["nope"]));
    assert!(matches!(got, Reply::NoPane { .. }), "{got:?}");
    assert_eq!(uids(&crew.canvases[0]), all);
}

/// A viewer with unsaved edits refuses the close, every time: the app's
/// own guard lets a second close through, and a script would make one.
#[test]
fn unsaved_edits_refuse_the_close_every_time() {
    let f = std::env::temp_dir().join("crew-paneclose-dirty.txt");
    std::fs::write(&f, "x").unwrap();
    let mut v = crate::viewpane::ViewPane::open(f);
    v.dirty = true;
    let view = crate::testpane::blank(PaneContent::View(v), GridSize { cols: 80, rows: 24 });
    let (a, uid) = (far(), view.uid);
    let mut crew = crew_of(vec![vec![a, view]]);
    for _ in 0..2 {
        let got = ask(&mut crew, Some("p0"), close(&["p1"]));
        assert!(matches!(got, Reply::Failed { .. }), "{got:?}");
        assert_eq!(crew.canvases[0].panes.len(), 2);
    }
    assert_eq!(crew.canvases[0].panes[1].uid, uid);
}

/// `focus` on a minimized pane in another window's other tab: that window
/// becomes the one in use, its tab comes on, the pane leaves the nav and
/// has the keyboard.
#[test]
fn focus_reaches_another_window_tab_and_the_nav() {
    let (mut target, other) = (far(), far());
    let id = crate::paneaddr::format(target.uid);
    target.hidden = true;
    let mut crew = crew_of(vec![vec![far()], vec![other, target]]);
    let c = &mut crew.canvases[1];
    let tab = c.tabs.add();
    c.panes[1].tab = tab;
    c.input.focused = true;
    c.reconcile_grid();
    assert_ne!(
        crew.canvases[1].tabs.active, tab,
        "the fixture starts elsewhere"
    );
    let got = ask(&mut crew, Some(&id), PaneAct::Focus);
    assert_eq!(got, Reply::Done { pane: id });
    let c = &crew.canvases[1];
    assert_eq!(crew.active, 1);
    assert_eq!((c.focused, c.input.focused), (1, false));
    assert!(!c.panes[1].hidden);
    assert_eq!(c.tabs.active, tab);
}

/// Through the route: the label is set, and the pane answers to it; a bad
/// one leaves the old label in place.
#[test]
fn the_label_is_set_and_the_pane_answers_to_it() {
    let p = far();
    let id = crate::paneaddr::format(p.uid);
    let mut crew = crew_of(vec![vec![p]]);
    let set = |t: &str| PaneAct::Label {
        text: Some(t.into()),
    };
    assert_eq!(
        ask(&mut crew, Some(&id), set("tests")),
        Reply::Done { pane: id.clone() }
    );
    assert_eq!(
        ask(&mut crew, Some("tests"), PaneAct::Status),
        Reply::Status {
            pane: id.clone(),
            records: vec![]
        }
    );
    assert!(matches!(
        ask(&mut crew, Some(&id), set("p3")),
        Reply::Failed { .. }
    ));
    assert_eq!(crew.canvases[0].panes[0].label.as_deref(), Some("tests"));
    ask(&mut crew, Some(&id), PaneAct::Label { text: None });
    assert_eq!(crew.canvases[0].panes[0].label, None);
}
