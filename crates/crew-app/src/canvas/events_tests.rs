//! `crew pane events` through the same `route_request` the socket feeds.
use super::tests::crew_of;
use super::Crew;
use crate::ipc_types::{Reply, Request, PROTOCOL_V};
use crate::paneevents::{Kind, PaneEvent};

fn far(name: &str) -> crate::pane::Pane {
    crate::pane::Pane {
        name: Some(name.to_string()),
        ..crate::testpane::blank(
            crate::pane::PaneContent::Far(crate::farpane::FarPane::new(std::env::temp_dir())),
            crew_term::GridSize { cols: 80, rows: 24 },
        )
    }
}

/// One poll, as the socket would deliver it.
fn poll(crew: &mut Crew, after: Option<u64>, pane: Option<&str>) -> Reply {
    let (tx, rx) = std::sync::mpsc::channel();
    let req = Request::PaneEvents {
        v: PROTOCOL_V,
        after,
        pane: pane.map(str::to_string),
        all: false,
    };
    crew.route_request(req, tx, 0);
    rx.try_recv().expect("an answer at once")
}

fn page(r: Reply) -> (Option<String>, Vec<PaneEvent>, u64) {
    match r {
        Reply::PaneEvents {
            pane, events, next, ..
        } => (pane, events, next),
        other => panic!("want PaneEvents, got {other:?}"),
    }
}

/// A label resolves to its `pane:N`, and the pane's own close still reaches
/// a client following that id after the label names nothing.
#[test]
fn a_followed_pane_reports_its_own_close() {
    let tests = far("tests");
    let id = crate::paneaddr::format(tests.uid);
    let mut crew = crew_of(vec![vec![far("other"), tests]]);
    let (pane, events, next) = page(poll(&mut crew, None, Some("tests")));
    assert_eq!(pane.as_deref(), Some(id.as_str()));
    assert!(events.is_empty(), "from now on, no backlog: {events:?}");
    crew.canvases[0].panes.truncate(1);
    let (_, events, _) = page(poll(&mut crew, Some(next), pane.as_deref()));
    let kinds: Vec<&Kind> = events.iter().map(|e| &e.kind).collect();
    let closed = Kind::PaneClosed {
        label: Some("tests".into()),
        kind: "far".into(),
    };
    assert_eq!(kinds, vec![&closed]);
    assert!(matches!(
        poll(&mut crew, None, Some("nope")),
        Reply::NoPane { .. }
    ));
}

/// A `crew pane run` pane: opened, then its command's code.
#[cfg(unix)]
#[test]
fn a_run_reports_its_code() {
    use super::run_tests::{crew, run, settle, spec};
    let (mut crew, near) = crew();
    let (_, _, next) = page(poll(&mut crew, None, None));
    let id = run(&mut crew, &near, spec(&["sh", "-c", "exit 7"]));
    assert!(matches!(settle(&mut crew, &id), Reply::Ended { .. }));
    let (_, events, _) = page(poll(&mut crew, Some(next), Some(&id)));
    let kinds: Vec<&Kind> = events.iter().map(|e| &e.kind).collect();
    assert!(
        matches!(kinds.first(), Some(Kind::PaneOpened { .. })),
        "{kinds:?}"
    );
    let ends: Vec<&&Kind> = kinds
        .iter()
        .filter(|k| matches!(k, Kind::RunFinished { .. }))
        .collect();
    assert_eq!(ends, vec![&&Kind::RunFinished { code: Some(7) }]);
}
