//! Shift+click in a terminal pane: the selection is carried to the click, as
//! in every terminal. With nothing selected it runs from the last click.
//!
//! A plain press leaves a mark in the terminal's own model (an empty
//! selection, `PtyTerm::sel_start`), so output moves it with the text it is on
//! and a cleared line takes it along: a Shift+click never starts from a
//! screen cell whose text has gone.
//!
//! Answered on RELEASE. Where a program has the mouse, Shift+drag is the only
//! way to start a selection, so a Shift press that moves still starts one;
//! one let go where it went down extends.
//!
//! Terminals only: the other panes select by screen cell ([`crate::gridsel`]),
//! which nothing moves with the text.
use crate::app::CrewApp;
use crate::pane::PaneContent;
use crate::select::Drag;

impl CrewApp {
    /// A left press on `cell` of pane `i`: a terminal takes a fresh mark
    /// there, and what was selected in it goes. True when Shift was down over
    /// something to extend instead, and it was left alone.
    pub(crate) fn mark_press(&mut self, i: usize, (col, row): (u16, u16), block: bool) -> bool {
        let shift = self.mods.state().shift_key();
        let Some(PaneContent::Terminal(t)) = self.panes.get_mut(i).map(|p| &mut p.content) else {
            return false;
        };
        if shift && t.pty.sel_held() {
            return true;
        }
        t.pty.sel_start(col, row, block);
        false
    }

    /// A Shift press let go where it went down: extend to it and copy, the
    /// rule every selection follows. False when it selected nothing.
    pub(crate) fn shift_click(&mut self, drag: &Drag) -> bool {
        let Some(PaneContent::Terminal(t)) = self.panes.get_mut(drag.pane).map(|p| &mut p.content)
        else {
            return false;
        };
        if !t.pty.sel_extend(drag.anchor.0, drag.anchor.1) {
            return false;
        }
        if let Some(text) = self.pane_selection_text(drag.pane) {
            self.copy_text(text);
        }
        true
    }
}

#[cfg(all(test, unix))]
#[path = "shiftclick_tests.rs"]
mod tests;
