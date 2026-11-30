//! Presses on crew's own docked buttons — the nav's RESTART card and a tile's
//! `[x]` / `[-]` — gathered in one place.
//!
//! All three share a rule: they must win over the focus/drag path in `events`,
//! or the click that closes a pane also focuses it and arms a text selection.
//! Grouping them keeps that ordering one decision instead of three, and keeps
//! `events.rs` (long before any of this) from growing another arm per button.
use crate::app::CrewApp;

/// What a press on a docked button asks the event loop to do.
pub(crate) enum Press {
    /// Nothing here: fall through to the focus/drag path.
    Miss,
    /// Handled (and already repainted): the click does nothing else.
    Done,
}

impl CrewApp {
    /// Test the docked buttons under the cursor, most-specific first, and act
    /// on the first hit.
    ///
    /// The nav's RESTART card leads: it sits in the sidebar, above every
    /// pane-row path, and it is the only one of the three whose outcome is to
    /// stop being this process — it asks for the same restart `/restart` does.
    pub(crate) fn docked_press(&mut self) -> Press {
        // A click anywhere but on the tree takes the keys back from it.
        if self.explorer_item_at_cursor().is_none() {
            self.sidebar.explorer.keys = None;
        }
        // …and from the Inbox or Far list: a click on one of its rows opens it as Enter would.
        self.sidebar.lists.keys = None;
        // The nav's chevron first: it sits on the card's legend row, above
        // every row the sidebar answers for.
        if self.nav_chevron_at_cursor() {
            self.toggle_nav_collapsed();
            return Press::Done;
        }
        // The activity bar's icons and gear, open or collapsed.
        if self.nav_bar_press() || self.explorer_press() {
            return Press::Done;
        }
        if self.restart_btn_at_cursor() {
            self.want_restart = true;
            return Press::Done;
        }
        // The Inbox and Far panels answer on every row under their rule — a Far row's `×`
        // first, the narrower target, or the row's open would claim it.
        if self.far_forget_press() || self.inbox_press() || self.far_press() {
            return Press::Done;
        }
        if let Some(i) = self.close_btn_at_cursor() {
            self.request_close(i);
        } else if let Some(i) = self.min_btn_at_cursor() {
            self.minimize_pane(i);
        } else {
            return Press::Miss;
        }
        self.redraw();
        Press::Done
    }
}
