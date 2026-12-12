//! The bar drives the content area: each icon brings its place on screen, Panes brings the work
//! back, and putting the panel away leaves the panes alone.
use super::{place_of, Place};
use crate::app::CrewApp;
use crate::navsection::NavSection;
use crate::pane::{Pane, PaneContent};

pub(crate) fn tile() -> Pane {
    Pane {
        glide: crate::glide::Glide::default(),
        content: PaneContent::Todo(crate::todopane::TodoPane::new()),
        grid: crew_term::GridSize { cols: 80, rows: 24 },
        rect: crate::spawn::PLACEHOLDER_RECT,
        label: None,
        name: None,
        dir: None,
        activity: false,
        bell: false,
        hidden: false,
        attention: None,
        born_ms: 0,
        uid: crate::paneaddr::next_uid(),
        zoom: None,
        tab: 0,
    }
}

/// Two work tiles on screen in the first tab, the nav open on Panes.
pub(crate) fn work() -> (CrewApp, u32) {
    let mut app = CrewApp {
        panes: vec![tile(), tile()],
        focused: 1,
        ..Default::default()
    };
    app.config.show_nav = true;
    app.config.nav_collapsed = false;
    app.config.nav_section = "panes".into();
    app.input.focused = false;
    app.reconcile_grid();
    let first = app.tabs.active;
    (app, first)
}

pub(super) fn focused_kind(app: &CrewApp) -> &PaneContent {
    &app.panes[app.focused].content
}

#[test]
fn every_section_but_panes_has_a_place() {
    for s in NavSection::ALL {
        assert_eq!(place_of(s).is_none(), s == NavSection::Panes, "{s:?}");
    }
    assert_eq!(place_of(NavSection::Far), Some(Place::Far));
    assert_eq!(place_of(NavSection::Inbox), Some(Place::Inbox));
    assert_eq!(place_of(NavSection::System), Some(Place::Dash));
}

/// THE complaint: pick Far and the right side changes too — not only the panel.
#[test]
fn far_on_the_bar_brings_far_on_screen() {
    let (mut app, first) = work();
    app.press_nav_section(NavSection::Far);
    app.reconcile_grid();
    assert_eq!(app.nav_section(), NavSection::Far, "the panel switched");
    assert!(matches!(focused_kind(&app), PaneContent::Far(_)));
    assert_ne!(app.tabs.active, first, "far has a tab of its own");
    assert_eq!(app.panes[0].tab, first, "the work stayed where it was");
}

#[test]
fn system_brings_the_dash_and_explorer_the_disk_map() {
    let (mut app, _) = work();
    app.press_nav_section(NavSection::System);
    app.reconcile_grid();
    assert!(matches!(focused_kind(&app), PaneContent::Dash(_)));
    app.press_nav_section(NavSection::Explorer);
    app.reconcile_grid();
    assert!(matches!(focused_kind(&app), PaneContent::Disk(_)));
}

/// A second visit goes to the place already open, wherever it is — it never stacks a copy.
#[test]
fn a_place_already_open_is_found_not_opened_again() {
    let (mut app, _) = work();
    app.press_nav_section(NavSection::Far);
    app.reconcile_grid();
    let far_tab = app.tabs.active;
    app.press_nav_section(NavSection::Panes);
    app.reconcile_grid();
    app.press_nav_section(NavSection::Far);
    app.reconcile_grid();
    let fars = app
        .panes
        .iter()
        .filter(|p| matches!(p.content, PaneContent::Far(_)))
        .count();
    assert_eq!(fars, 1);
    assert_eq!(app.tabs.active, far_tab);
    assert_eq!(app.tabs.list.len(), 2);
}

/// Panes is the way back: to the tab the bar took you from, on the tile you were on.
#[test]
fn panes_brings_the_work_back() {
    let (mut app, first) = work();
    app.press_nav_section(NavSection::System);
    app.reconcile_grid();
    app.press_nav_section(NavSection::Far);
    app.reconcile_grid();
    app.press_nav_section(NavSection::Panes);
    app.reconcile_grid();
    assert_eq!(app.tabs.active, first);
    assert_eq!(app.focused, 1, "the tile used last");
    assert_eq!(app.nav_section(), NavSection::Panes);
}

/// THE user's case: the panel already on Far (picked earlier, restored, `/nav far`) and the grid
/// beside it — Far brings Far on screen; it does not just close the folder list.
#[test]
fn far_with_the_panel_already_on_far_still_brings_far_on() {
    let (mut app, first) = work();
    app.config.nav_section = "far".into();
    app.press_nav_section(NavSection::Far);
    app.reconcile_grid();
    assert!(!app.config.nav_collapsed, "the panel stays open");
    assert!(matches!(focused_kind(&app), PaneContent::Far(_)));
    assert_ne!(app.tabs.active, first);
}

/// With both sides already showing the section, its icon puts the panel away — and only that.
#[test]
fn a_second_press_puts_the_panel_away_and_leaves_the_place() {
    let (mut app, _) = work();
    app.press_nav_section(NavSection::Far);
    app.reconcile_grid();
    let tab = app.tabs.active;
    app.press_nav_section(NavSection::Far);
    app.reconcile_grid();
    assert!(app.config.nav_collapsed, "the panel went away");
    assert_eq!(app.tabs.active, tab);
    assert!(matches!(focused_kind(&app), PaneContent::Far(_)));
}

/// `/nav far` switches the panel alone: a command naming a section is not a request to leave.
#[test]
fn the_nav_command_switches_the_panel_alone() {
    let (mut app, first) = work();
    app.nav_command("far");
    assert_eq!(app.nav_section(), NavSection::Far);
    assert_eq!(app.tabs.active, first);
    assert_eq!(app.panes.len(), 2);
}
