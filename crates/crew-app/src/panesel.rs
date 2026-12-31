//! The panes whose selection is on their text rather than on screen cells: a
//! transcript ([`crate::chatsel`]) and a document being read
//! ([`crate::viewpane::readsel`]). One door to both, so a gesture cannot know
//! one of them and forget the other.
//!
//! A terminal keeps its own in alacritty's model, a document being edited in
//! source bytes ([`crate::viewmouse`]), and every other pane has none and is
//! selected by cells ([`crate::gridsel`]).
use crate::gridmark::Grain;
use crate::pane::{Pane, PaneContent};

impl Pane {
    /// Whether it holds a mark or a selection of its own.
    pub(crate) fn own_sel(&self) -> bool {
        match &self.content {
            PaneContent::Chat(c) => c.sel.is_some(),
            PaneContent::View(v) => v.sel.is_some(),
            _ => false,
        }
    }

    /// Its selected text; the outer `None` when it holds nothing of its own.
    pub(crate) fn own_sel_text(&self) -> Option<Option<String>> {
        let cols = self.grid.cols;
        match &self.content {
            _ if !self.own_sel() => None,
            PaneContent::Chat(c) => Some(c.sel_text(cols)),
            PaneContent::View(v) => Some(v.read_text(cols)),
            _ => None,
        }
    }

    /// A plain press on `cell`. False when it is on no text of its own.
    pub(crate) fn own_sel_press(&mut self, cell: (u16, u16)) -> bool {
        match &mut self.content {
            PaneContent::Chat(c) => c.sel_press(cell, self.grid),
            PaneContent::View(v) => v.read_press(cell, self.grid),
            _ => false,
        }
    }

    /// Whether a Shift press has something of its own to extend.
    pub(crate) fn own_sel_holds(&self) -> bool {
        match &self.content {
            PaneContent::Chat(c) => c.press_btn.is_none() && c.sel_holds(self.grid),
            PaneContent::View(v) => v.read_holds(self.grid),
            _ => false,
        }
    }

    /// The word or line at `cell`. False on any other text.
    pub(crate) fn own_sel_run(&mut self, cell: (u16, u16), grain: Grain) -> bool {
        match &mut self.content {
            PaneContent::Chat(c) => c.sel_run(cell, self.grid, grain),
            PaneContent::View(v) => v.read_run(cell, self.grid, grain),
            _ => false,
        }
    }

    /// Carry its selection to `cell`. False when it holds none.
    pub(crate) fn own_sel_to(&mut self, cell: (u16, u16)) -> bool {
        let own = self.own_sel();
        match &mut self.content {
            PaneContent::Chat(c) if own => c.sel_to(cell, self.grid),
            PaneContent::View(v) if own => v.read_to(cell, self.grid),
            _ => {}
        }
        own
    }

    /// The rows a drag that began in its text has not left, `(first, end)`.
    pub(crate) fn own_sel_reach(&self) -> Option<(u16, u16)> {
        match &self.content {
            PaneContent::Chat(c) if self.own_sel() => c.sel_reach(self.grid),
            PaneContent::View(v) => v.read_reach(self.grid),
            _ => None,
        }
    }

    pub(crate) fn drop_own_sel(&mut self) {
        match &mut self.content {
            PaneContent::Chat(c) => c.sel = None,
            PaneContent::View(v) => v.sel = None,
            _ => {}
        }
    }
}

#[cfg(all(test, unix))]
#[path = "panesel_tests.rs"]
mod tests;

#[cfg(all(test, unix))]
#[path = "paneselclick_tests.rs"]
mod click_tests;
