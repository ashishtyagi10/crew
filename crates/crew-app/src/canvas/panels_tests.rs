//! `crew pane ls`'s `exit` and `tab`, and `capture --unwrap`, through the
//! same `route_request` the socket feeds (pane-control step 12).
use super::run_tests::{crew, run, settle, spec};
use super::tests::ask;
use crate::ipc_types::{PaneCard, Reply, Request};
use crate::pane::PaneContent;
use crate::paneops::{CaptureWhat, PaneAct};
use crew_term::GridSize;

use super::Crew;

fn roster(crew: &mut Crew) -> Vec<PaneCard> {
    let (tx, rx) = std::sync::mpsc::channel();
    let v = crate::ipc_types::PROTOCOL_V;
    crew.route_request(Request::Panes { v }, tx, 0);
    match rx.try_recv().expect("a reply, at once") {
        Reply::Roster { panes } => panes,
        other => panic!("want Roster, got {other:?}"),
    }
}

fn card<'a>(cards: &'a [PaneCard], id: &str) -> &'a PaneCard {
    cards.iter().find(|c| c.uid.as_deref() == Some(id)).unwrap()
}

/// A run pane that exited 7 says so in `ls`, though its own end is hidden
/// from the spans; a shell that ran nothing has no code.
#[test]
fn a_run_panes_code_is_its_exit() {
    let (mut crew, near) = crew();
    let mut s = spec(&["sh", "-c", "exit 7"]);
    s.close = false;
    let id = run(&mut crew, &near, s);
    assert!(matches!(
        settle(&mut crew, &id),
        Reply::Ended { code: Some(7), .. }
    ));
    let cards = roster(&mut crew);
    assert_eq!(card(&cards, &id).exit, Some(7));
    assert_eq!(card(&cards, &near).exit, None);
}

/// Each pane's tab is the nav's number for it; a pane not yet adopted by a
/// tab counts in the one on screen.
#[test]
fn each_pane_names_its_tab_by_the_navs_number() {
    let (mut crew, near) = crew();
    let id = run(&mut crew, &near, spec(&["sleep", "30"]));
    let c = &mut crew.canvases[0];
    let second = c.tabs.add();
    c.panes[1].tab = second;
    c.panes[0].tab = 0;
    let cards = roster(&mut crew);
    assert_eq!(card(&cards, &id).tab, Some(2));
    assert_eq!(card(&cards, &near).tab, Some(1));
}

/// `--unwrap` reaches the crew: a line the pane wrapped comes back whole,
/// the space at the wrap column kept; without it, as the rows are drawn.
#[test]
fn unwrap_joins_what_the_pane_wrapped() {
    let grid = GridSize { cols: 10, rows: 6 };
    let sh = crate::pane::spawn_pane("/bin/sh", "/bin/sh", grid, None).unwrap();
    let id = crate::paneaddr::format(sh.uid);
    let mut crew = super::tests::crew_of(vec![vec![sh]]);
    let read = |crew: &mut Crew, unwrap| {
        let what = CaptureWhat::Screen;
        match ask(crew, Some(&id), PaneAct::Capture { what, unwrap }) {
            Reply::Text { text, .. } => text,
            other => panic!("want Text, got {other:?}"),
        }
    };
    // The prompt first: sent before it, the line is echoed ahead of it and
    // dash then prints `$ ` in front of the OUTPUT, which wraps differently.
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !read(&mut crew, false).contains('$') {
        assert!(std::time::Instant::now() < end, "no prompt");
        if let PaneContent::Terminal(t) = &mut crew.canvases[0].panes[0].content {
            t.pty.try_read();
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    let send = PaneAct::Send {
        text: "printf 'abcdefghi %s\\n' jklm".into(),
        submit: true,
    };
    ask(&mut crew, Some(&id), send);
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !read(&mut crew, true).lines().any(|l| l == "abcdefghi jklm") {
        assert!(
            std::time::Instant::now() < end,
            "{:?}",
            read(&mut crew, true)
        );
        if let PaneContent::Terminal(t) = &mut crew.canvases[0].panes[0].content {
            t.pty.try_read();
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    let rows = read(&mut crew, false);
    assert!(
        rows.lines().any(|l| l == "abcdefghi") && rows.lines().any(|l| l == "jklm"),
        "{rows:?}"
    );
}
