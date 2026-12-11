//! Panes as the way back, and places found where they already stand. Split from
//! `navdrive_tests` for the line cap; the fixtures are its.
use super::tests::{tile, work};
use crate::navsection::NavSection;
use crate::pane::{Pane, PaneContent};

/// A viewer alone in a tab (the Explorer opens files so) is not work: Panes leaves it, for the
/// tab the bar last took you from — not merely the first tab.
#[test]
fn panes_leaves_a_viewer_tab_for_the_tab_you_left() {
    let (mut app, first) = work();
    app.own_tab();
    let second = app.tabs.active;
    app.panes.push(Pane {
        tab: second,
        ..tile()
    });
    app.focused = 2;
    app.reconcile_grid();
    app.press_nav_section(NavSection::System);
    app.reconcile_grid();
    app.own_tab();
    let third = app.tabs.active;
    let f = std::env::temp_dir().join("navdrive-viewer.txt");
    let v = crate::viewpane::ViewPane::open(f);
    app.panes.push(Pane {
        tab: third,
        content: PaneContent::View(v),
        ..tile()
    });
    app.focused = app.panes.len() - 1;
    app.reconcile_grid();
    app.press_nav_section(NavSection::Panes);
    app.reconcile_grid();
    assert_eq!(app.tabs.active, second, "not {first}: the tab you left");
    assert_eq!(app.focused, 2);
}

/// Activity finds the activity log's viewer already open rather than opening another.
#[test]
fn activity_finds_the_log_viewer_already_open() {
    let (mut app, _) = work();
    let log = crate::activitylog::path().expect("a config dir");
    app.own_tab();
    let tab = app.tabs.active;
    let v = crate::viewpane::ViewPane::open(log);
    app.panes.push(Pane {
        tab,
        content: PaneContent::View(v),
        ..tile()
    });
    app.focused = 0;
    app.activate_tab(app.panes[0].tab);
    app.reconcile_grid();
    let (panes, tabs) = (app.panes.len(), app.tabs.list.len());
    app.press_nav_section(NavSection::Activity);
    app.reconcile_grid();
    assert_eq!(app.focused, 2);
    assert_eq!(app.tabs.active, tab);
    assert_eq!((app.panes.len(), app.tabs.list.len()), (panes, tabs));
}
