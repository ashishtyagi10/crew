//! Where `crew pane run` opens its pane, and that it takes nothing from the
//! user (split from `panerun_tests` for the line cap).
use super::run_tests::{crew, run, spec};
use crate::paneops::{Place, RunSpec};

/// A run leaves the keyboard, the tab on screen and the grid as they were;
/// `--tab` and `--hidden` panes survive the frame's bookkeeping.
#[test]
fn run_takes_nothing_from_the_user() {
    for place in [Place::Here, Place::Tab, Place::Hidden] {
        let (mut crew, near) = crew();
        let c = &crew.canvases[0];
        let before = (c.focused, c.input.focused, c.tabs.active);
        let s = RunSpec {
            place,
            ..spec(&["sleep", "5"])
        };
        run(&mut crew, &near, s);
        let c = &mut crew.canvases[0];
        c.reconcile_grid();
        c.reconcile_grid();
        assert_eq!(
            (c.focused, c.input.focused, c.tabs.active),
            before,
            "{place:?}"
        );
        let (old, new) = (&c.panes[0], &c.panes[1]);
        assert_eq!(new.hidden, place == Place::Hidden, "{place:?}");
        assert_eq!(new.tab == old.tab, place != Place::Tab, "{place:?}");
        assert!(
            c.tabs.pos(new.tab).is_some(),
            "{place:?}: its tab was pruned"
        );
    }
}

/// `--focus` brings the new pane forward.
#[test]
fn focus_gives_the_new_pane_the_keyboard() {
    let (mut crew, near) = crew();
    let s = RunSpec {
        focus: true,
        ..spec(&["sleep", "5"])
    };
    run(&mut crew, &near, s);
    assert_eq!(crew.canvases[0].focused, 1);
}

/// `--here` is the caller's tab, even when another tab is on screen.
#[test]
fn here_is_the_callers_tab_not_the_one_on_screen() {
    let (mut crew, _) = crew();
    let c = &mut crew.canvases[0];
    c.reconcile_grid();
    let shown = c.tabs.active;
    let other = c.tabs.add();
    let grid = crew_term::GridSize { cols: 80, rows: 10 };
    let mut caller = crate::pane::spawn_pane("/bin/sh", "/bin/sh", grid, None).unwrap();
    caller.tab = other;
    let caller_id = crate::paneaddr::format(caller.uid);
    c.panes.push(caller);
    c.reconcile_grid();
    assert_eq!(c.tabs.active, shown);
    let id = run(&mut crew, &caller_id, spec(&["sleep", "5"]));
    let c = &mut crew.canvases[0];
    c.reconcile_grid();
    let new = c
        .panes
        .iter()
        .find(|p| crate::paneaddr::format(p.uid) == id)
        .unwrap();
    assert_eq!((new.tab, c.tabs.active), (other, shown));
}
