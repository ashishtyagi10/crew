//! The pointer's shape: what the thing under it can do.
//!
//! Crew never set a cursor icon, so the arrow looked identical over a shell's
//! output, over the `[x]` that kills it, and over a card that can be picked up
//! and carried. Every one of those is a different verb, and the pointer is
//! where an interface says so before anything is clicked.
//!
//! The mapping is a pure function of what is under the cursor, so it can be
//! read without a window; the app applies it once per pointer move, only when
//! the answer changes.
use winit::window::CursorIcon;

use crate::app::CrewApp;

/// What the pointer is over, most specific first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Over {
    /// Carrying a card (see [`crate::panedrag`]) — outranks everything, since
    /// the gesture continues wherever the pointer travels.
    Carrying,
    /// The sidebar's resize edge, or a pane's scroll gutter — both are
    /// one-dimensional handles, and both say so with a resize arrow.
    NavEdge,
    /// A pane's scroll gutter — a vertical handle, so a vertical arrow.
    Gutter,
    /// A control: a border button, a nav row, a strip thumbnail, the `+N`
    /// overflow tile.
    Control,
    /// A card's legend row — the handle a card is picked up by.
    Handle,
    /// A URL or file reference drawn as a link ([`crate::linkhover`]) — one
    /// modifier away from opening a browser or a viewer, and until now
    /// wearing the same I-beam as the prose beside it.
    Link,
    /// A program asked for this shape with OSC 22 and nothing of crew's own
    /// is under the pointer ([`self::prog`]).
    Program(CursorIcon),
    /// Text: a pane's content, or the input bar.
    Text,
    /// The page itself.
    Page,
}

/// The icon for what is under the pointer.
pub(crate) fn icon(over: Over) -> CursorIcon {
    match over {
        // `Grabbing`, not `Grab`: this is a gesture already in progress.
        Over::Carrying => CursorIcon::Grabbing,
        Over::NavEdge => CursorIcon::ColResize,
        Over::Gutter => CursorIcon::RowResize,
        Over::Control => CursorIcon::Pointer,
        Over::Handle => CursorIcon::Grab,
        // The same hand a control gets: both are "this does something when
        // you press it", and inventing a third shape for the distinction
        // would be a shape nobody has learned.
        Over::Link => CursorIcon::Pointer,
        Over::Program(shape) => shape,
        Over::Text => CursorIcon::Text,
        Over::Page => CursorIcon::Default,
    }
}

impl CrewApp {
    /// What the pointer is over right now.
    pub(crate) fn pointer_over(&self) -> Over {
        if self.card_drag.is_some() {
            return Over::Carrying;
        }
        if self.gutter_drag.is_some() {
            return Over::Gutter;
        }
        if self.cursor_on_nav_edge() {
            return Over::NavEdge;
        }
        if self.cursor_on_gutter() {
            return Over::Gutter;
        }
        // A toast is an overlay above everything, so it answers first — and
        // it is always clickable (open, or dismiss), so it is always a
        // control.
        if self.cursor_in && self.toasts.index_at(self.cursor.0, self.cursor.1).is_some() {
            return Over::Control;
        }
        if self.hover_btn().is_some()
            || self.bar_at_cursor().is_some()
            || self.explorer_item_at_cursor().is_some()
            || self.on_list_panel()
            || self.pane_at_sidebar().is_some()
            || self.tab_at_nav().is_some()
            || self.cursor_on_overflow()
        {
            return Over::Control;
        }
        // Inside a pane, content selects and the legend row carries: the same
        // split the mouse gestures already use, told the same way.
        match (self.pane_at_cursor(), self.cursor_any_cell()) {
            (Some(i), Some(_))
                if crate::linkhover::any()
                    || self.plan_hover_on(i)
                    || self.popup_hover_on(i)
                    || self.todo_hover_on(i)
                    || self.inbox_hover_on(i)
                    || self.fold_hover_on(i) =>
            {
                Over::Link
            }
            // Crew's own targets above won; below them the program under the
            // pointer decides (OSC 22), unless a selection drag is on.
            (Some(i), Some(_)) => match self.program_pointer(i) {
                Some(shape) => Over::Program(shape),
                None => Over::Text,
            },
            (Some(_), None) => Over::Handle,
            // The bar's palette rows: the hand, before the bar's I-beam.
            (None, _) if self.bar_popup_hover_on() => Over::Link,
            (None, _) if self.cursor_in_input() => Over::Text,
            _ => Over::Page,
        }
    }

    /// Whether pane `i` has a foldable card row under the pointer: the one
    /// clickable thing in a transcript, which wore the text I-beam.
    fn fold_hover_on(&self, i: usize) -> bool {
        let Some((row, _)) = self.cursor_rowcol(i).filter(|(r, _)| *r >= 0) else {
            return false;
        };
        let grid = self.panes[i].grid;
        match &self.panes[i].content {
            crate::pane::PaneContent::Chat(c) => c.fold_target_at(grid.cols, grid.rows, row as u16),
            _ => false,
        }
    }

    /// Set the window's cursor to match, if it changed. Called on every
    /// pointer move, so the "if it changed" is what keeps it free.
    pub(crate) fn pointer_sync(&mut self) {
        // The link under the pointer decides the shape, so it is answered
        // BEFORE the shape is asked for — and a run that moved repaints, since
        // the hovered run's weight is part of the frame.
        // Non-short-circuit: both hovers must re-sync on every move.
        if self.plan_hover_sync()
            | self.link_hover_sync()
            | self.popup_hover_sync()
            | self.todo_hover_sync()
            | self.inbox_hover_sync()
        {
            self.redraw();
        }
        let want = icon(self.pointer_over());
        if self.cursor_icon == want {
            return;
        }
        self.cursor_icon = want;
        if let Some(w) = &self.window {
            w.set_cursor(want);
        }
    }
}

#[path = "pointerprog.rs"]
pub(crate) mod prog;

#[cfg(test)]
#[path = "pointer_tests.rs"]
mod tests;
