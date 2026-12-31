//! The mouse in a viewer pane being edited: a press puts the caret there, a
//! drag selects, a double or triple click takes the word or line, Shift+click
//! carries the selection. What each does to the text is the document's own
//! ([`crate::viewpane::mousesel`]); this is the grid's half, riding the drag
//! every other pane arms ([`crate::select`]), so the pointer's shape, a drag
//! off the pane's edge and a pane that closes under one need no second answer.
use crate::app::CrewApp;
use crate::pane::{Pane, PaneContent};
use crate::select::Drag;

impl CrewApp {
    /// A left press in a viewer pane being edited. False anywhere else.
    pub(crate) fn view_edit_click(&mut self) -> bool {
        let Some((i, col, row)) = self.cursor_any_cell() else {
            return false;
        };
        let shift = self.mods.state().shift_key();
        let pane = &mut self.panes[i];
        let (uid, cols) = (pane.uid, pane.grid.cols);
        let PaneContent::View(v) = &mut pane.content else {
            return false;
        };
        if v.caret.is_none() {
            return false;
        }
        let mut drag = Drag::widened((i, uid), (col, row), false);
        // A Shift press extends; it is no click of a run, and starts none.
        let run = match shift {
            true => 1,
            false => crate::selrun::run_on(&mut self.last_click, i, Some((col, row)), false),
        };
        match run {
            1 => {
                drag.widened = false;
                v.mouse_press((usize::from(row), col), shift, cols);
            }
            _ => {
                drag = Drag::widened((i, uid), (col, row), run == 3);
                v.mouse_run(drag.grain(), cols);
            }
        }
        if shift {
            self.last_click = None;
        }
        self.drag = Some(drag);
        self.cell_sel = None;
        self.drop_chat_sels(None);
        self.focused = i;
        self.input.focused = false;
        true
    }

    /// The button came up on pane `i`.
    pub(crate) fn view_edit_release(&mut self, i: usize) {
        if let Some(p) = self.panes.get_mut(i) {
            let grid = p.grid;
            match &mut p.content {
                PaneContent::View(v) => v.mouse_settle(grid.cols, grid.rows),
                PaneContent::Chat(c) => c.sel_release(grid.cols),
                _ => {}
            }
        }
    }

    /// Drop what is selected in every chat but pane `kept`: one selection
    /// is lit at a time.
    pub(crate) fn drop_chat_sels(&mut self, kept: Option<usize>) {
        for (i, p) in self.panes.iter_mut().enumerate() {
            match &mut p.content {
                PaneContent::Chat(c) if kept != Some(i) => c.sel = None,
                _ => {}
            }
        }
    }

    /// End a drag nobody will let go of here: the program under another press
    /// took the mouse, or the document it is on stopped being edited.
    pub(crate) fn drop_drag(&mut self) {
        if let Some(d) = self.drag.take() {
            self.view_edit_release(d.pane);
        }
    }
}

/// Carry `d`'s selection to cell `at` of `pane`. False when it is no document
/// being edited and no transcript's own, and the drag is another's to answer.
pub(crate) fn drag(pane: &mut Pane, d: &Drag, (col, row): (u16, u16)) -> bool {
    let cols = pane.grid.cols;
    match &mut pane.content {
        PaneContent::View(v) if v.caret.is_some() => {
            // The run's first click may have moved the text sideways: a hand
            // that slips a cell has not asked for what is there now.
            match d.widened && crate::selrun::same_spot(Some(d.anchor), Some((col, row)), false) {
                true => v.mouse_home(d.grain(), cols),
                false => v.mouse_drag((usize::from(row), col), d.grain(), cols),
            }
            true
        }
        PaneContent::Chat(c) if c.sel.is_some() => {
            // A Shift press kept the older mark; moving, it starts its own.
            if d.extend && !d.moved {
                c.sel_press(d.anchor, pane.grid);
            }
            c.sel_to((col, row), pane.grid);
            true
        }
        _ => false,
    }
}

#[cfg(all(test, unix))]
#[path = "viewmouse_tests.rs"]
mod tests;

#[cfg(all(test, unix))]
#[path = "viewmouseend_tests.rs"]
mod end_tests;
