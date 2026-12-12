//! The activity bar drives the content area too, not only the panel beside it.
//!
//! A click on an icon used to swap the nav's panel and leave the panes as they were: pick Far
//! and the folder list changed, the grid beside it did not. VS Code's left edge moves both, and
//! so does crew's now: each section has a PLACE, the full-size pane that is its other half, and
//! a click brings that place on screen — the one already open if there is one (in whatever tab
//! it sits), else a fresh one in a tab of its own, as `/far` and `/inbox` always opened.
//!
//! The Panes icon is the way back: it returns to the tab you were working in when the bar took
//! you away (or the first tab that still holds work), on the tile used last.
//!
//! Only a press on the bar drives the content area. A restored `nav_section`, `/nav` and
//! Cmd+Shift+E switch the panel alone: none of them is a request to leave the panes.
use crate::app::CrewApp;
use crate::navsection::NavSection;
use crate::pane::{Pane, PaneContent};

/// The full-size pane a section brings on screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Place {
    /// `/dash`: the machine, given a whole pane.
    Dash,
    /// The activity log, in the viewer (`/log`).
    Log,
    /// `/disk`: the working directory as a treemap.
    Disk,
    /// The mail pane (`/inbox`).
    Inbox,
    /// The dual-panel file manager (`/far`).
    Far,
}

/// The section's place; `None` for Panes, whose place is the grid itself. One exhaustive match,
/// so a new section does not compile until it says where it leads.
pub(crate) fn place_of(s: NavSection) -> Option<Place> {
    match s {
        NavSection::Panes => None,
        NavSection::System => Some(Place::Dash),
        NavSection::Activity => Some(Place::Log),
        NavSection::Explorer => Some(Place::Disk),
        NavSection::Inbox => Some(Place::Inbox),
        NavSection::Far => Some(Place::Far),
    }
}

/// Whether `p` is a section's place rather than work: what Panes leads away from.
fn is_place(p: &Pane) -> bool {
    [
        Place::Dash,
        Place::Log,
        Place::Disk,
        Place::Inbox,
        Place::Far,
    ]
    .into_iter()
    .any(|pl| pl.holds(p))
}

impl Place {
    /// Whether `p` is this place.
    pub(crate) fn holds(self, p: &Pane) -> bool {
        match (self, &p.content) {
            (Place::Dash, PaneContent::Dash(_)) => true,
            (Place::Disk, PaneContent::Disk(_)) => true,
            (Place::Inbox, PaneContent::Inbox(_)) => true,
            (Place::Far, PaneContent::Far(_)) => true,
            (Place::Log, PaneContent::View(v)) => {
                crate::activitylog::path().is_some_and(|l| v.path == l)
            }
            _ => false,
        }
    }
}

impl CrewApp {
    /// A press on section `s`'s icon: the panel switches to it and the content area goes to its
    /// place. Only when both already show it does the press put the panel away — with the panel
    /// on Far and the grid beside it, Far brings Far on, it does not close the folder list.
    pub(crate) fn press_nav_section(&mut self, s: NavSection) {
        let open = !self.config.nav_collapsed && self.nav_section() == s;
        if open && self.content_shows(s) {
            self.pick_nav_section(s);
            return;
        }
        if !open {
            self.pick_nav_section(s);
        }
        self.drive_content(s);
    }

    /// Whether the content area already shows section `s`'s place (for Panes, the grid).
    fn content_shows(&self, s: NavSection) -> bool {
        let i = self.focused;
        let shown = i < self.panes.len() && self.in_active_tab(i) && !self.panes[i].hidden;
        match place_of(s) {
            None => self.zoomed_pane().is_none() && shown && self.work_tile(i),
            Some(place) => shown && place.holds(&self.panes[i]),
        }
    }

    /// Bring section `s`'s place on screen; for Panes, the grid.
    pub(crate) fn drive_content(&mut self, s: NavSection) {
        match place_of(s) {
            None => self.back_to_panes(),
            Some(place) => self.visit(place),
        }
    }

    /// Whether pane `i` is a work tile on the grid on screen.
    fn work_tile(&self, i: usize) -> bool {
        self.on_grid(i) && !is_place(&self.panes[i])
    }

    fn visit(&mut self, place: Place) {
        if (0..self.panes.len()).any(|i| self.work_tile(i)) {
            self.sidebar.home_tab = Some(self.tabs.active);
        }
        if let Some(i) = self.panes.iter().position(|p| place.holds(p)) {
            self.activate_tab(self.panes[i].tab);
            self.focused = i;
            self.input.focused = false;
            return;
        }
        match place {
            Place::Dash => {
                self.own_tab();
                self.spawn_dash_pane();
            }
            Place::Disk => {
                // The map is of the folder the Explorer's tree shows, read before the tab moves.
                let root = self.explorer_root();
                self.own_tab();
                self.spawn_disk_pane(Some(root));
            }
            Place::Log => self.open_log(),
            Place::Inbox => self.inbox_command(""),
            Place::Far => self.far_in_own_tab(),
        }
    }

    /// Back to the work: the tab the bar last took you from, else the first that holds work — a
    /// tile, not a viewer standing alone in a tab — on its tile used last. Nothing moves when there is no work anywhere.
    fn back_to_panes(&mut self) {
        let holds_work = |a: &Self, id: u32| {
            a.panes
                .iter()
                .any(|p| p.tab == id && !p.hidden && !p.zoomed() && !is_place(p))
        };
        let here = self.tabs.active;
        let home = [Some(here), self.sidebar.home_tab]
            .into_iter()
            .flatten()
            .chain(self.tabs.list.iter().map(|t| t.id))
            .find(|&id| holds_work(self, id));
        let Some(home) = home else {
            return;
        };
        self.activate_tab(home);
        let recent = self
            .grid
            .recent()
            .iter()
            .copied()
            .find(|&i| self.work_tile(i));
        let pick = recent.or_else(|| (0..self.panes.len()).find(|&i| self.work_tile(i)));
        if let Some(i) = pick {
            self.focused = i;
            self.input.focused = false;
        }
    }
}

#[cfg(test)]
#[path = "navdrive_tests.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "navdriveback_tests.rs"]
mod back;
