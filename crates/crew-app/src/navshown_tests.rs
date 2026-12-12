//! The mask names exactly the sections whose place you can see.
use super::*;
use crate::navdrive::tests::{tile, work};
use crate::pane::{Pane, PaneContent};

fn dash() -> Pane {
    Pane {
        content: PaneContent::Dash(crate::dashpane::DashPane::new()),
        zoom: Some(false),
        ..tile()
    }
}

#[test]
fn a_place_tiled_beside_the_work_marks_its_section_only() {
    let (mut app, _) = work();
    assert_eq!(app.places_shown(), 0, "work alone marks nothing");
    app.panes.push(dash());
    app.reconcile_grid();
    assert_eq!(app.places_shown(), bit(NavSection::System));
}

#[test]
fn a_place_hidden_or_in_another_tab_is_not_on_screen() {
    let (mut app, first) = work();
    app.panes.push(Pane {
        hidden: true,
        ..dash()
    });
    app.reconcile_grid();
    assert_eq!(app.places_shown(), 0, "hidden");
    app.panes[2].hidden = false;
    app.panes[2].tab = first + 1000;
    assert_eq!(app.places_shown(), 0, "in a tab that is not active");
}

#[test]
fn a_zoomed_pane_covers_the_places_under_it() {
    let (mut app, _) = work();
    app.panes.push(dash());
    app.reconcile_grid();
    (app.focused, app.panes[0].zoom) = (0, Some(true));
    assert_eq!(app.places_shown(), 0, "the zoom covers the dash");
    app.panes[0].zoom = Some(false);
    (app.focused, app.panes[2].zoom) = (2, Some(true));
    assert_eq!(
        app.places_shown(),
        bit(NavSection::System),
        "the zoom IS the dash"
    );
}

/// Far, Inbox and the viewer zoom when focused: unfocused, such a pane is on no grid and
/// drawn nowhere, so its section is not marked.
#[test]
fn a_pane_that_zooms_when_focused_is_not_on_screen_until_it_is() {
    let (mut app, _) = work();
    app.panes.push(Pane {
        zoom: Some(true), // as the kind's own default would have it
        ..dash()
    });
    app.reconcile_grid();
    assert_eq!(app.places_shown(), 0, "behind the grid");
    app.focused = 2;
    assert_eq!(
        app.places_shown(),
        bit(NavSection::System),
        "focused: the whole screen"
    );
}

#[test]
fn every_section_has_its_own_bit() {
    let bits: Vec<u8> = NavSection::ALL.into_iter().map(bit).collect();
    for (i, b) in bits.iter().enumerate() {
        assert_eq!(b.count_ones(), 1);
        assert!(!bits[..i].contains(b));
    }
}
