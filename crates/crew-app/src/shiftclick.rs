//! Shift+click: the selection is carried to the click, as in every terminal.
//! With nothing selected it runs from the last click.
//!
//! A plain press leaves a mark. In a terminal it is in the model (an empty
//! selection, `PtyTerm::sel_start`), so output moves it with the text it is on
//! and a cleared line takes it along; every other pane is made of screen
//! cells, and its mark ([`crate::gridmark`]) lapses when their text moves,
//! but for a transcript's, which is on its text too ([`crate::chatsel`]).
//!
//! Answered on RELEASE. Where a program has the mouse, Shift+drag is the only
//! way to start a selection, so a Shift press that moves still starts one;
//! one let go where it went down extends. The other panes do the same, so the
//! gesture is one.
use crate::app::CrewApp;
use crate::gridmark::Grain;
use crate::pane::PaneContent;
use crate::select::Drag;

impl CrewApp {
    /// A left press on `cell` of pane `i`: it takes a fresh mark there, and
    /// what was selected in it goes. True when Shift was down over something
    /// to extend instead, and it was left alone.
    pub(crate) fn mark_press(&mut self, i: usize, (col, row): (u16, u16), block: bool) -> bool {
        let shift = self.mods.state().shift_key();
        let armed = self.plan_armed(i);
        if let Some(p) = self.panes.get_mut(i) {
            if let PaneContent::Chat(c) = &mut p.content {
                if shift && !armed && c.sel_holds((col, row), p.grid) {
                    return true;
                }
                if c.sel_press((col, row), p.grid) {
                    self.grid_mark = None;
                    return false;
                }
            }
        }
        let Some(PaneContent::Terminal(t)) = self.panes.get_mut(i).map(|p| &mut p.content) else {
            if shift && !armed && self.grid_mark_holds(i, (col, row)) {
                return true;
            }
            self.grid_mark_at(i, (col, row), Grain::Cell);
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
        let (col, row) = drag.anchor;
        match self.panes.get_mut(drag.pane).map(|p| &mut p.content) {
            Some(PaneContent::Terminal(t)) => {
                if !t.pty.sel_extend(col, row) {
                    return false;
                }
            }
            // Extending to nothing (its text just moved) is still no plain click.
            Some(_) => self.grid_extend(drag.pane, (col, row)),
            None => return false,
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
