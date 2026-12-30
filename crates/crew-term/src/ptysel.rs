//! Mouse selection on a pty's screen — child module of `pty`, split from
//! `ptyview` for the 200-line cap. The rules are `modelsel`'s.
use super::*;

impl PtyTerm {
    /// Begin a mouse selection at viewport cell (col, row); `block` = rectangular.
    /// Until it is extended it is a mark: nothing is drawn, nothing is text.
    pub fn sel_start(&mut self, col: u16, row: u16, block: bool) {
        self.core.sel_start(col, row, block);
    }

    /// Whether a selection or a press's mark is held: there is a place for a
    /// Shift+click to extend from.
    pub fn sel_held(&self) -> bool {
        self.core.sel_held()
    }

    /// A Shift+click: carry what is held to viewport cell (col, row). False
    /// when there was nothing to carry, or nowhere to carry it.
    pub fn sel_extend(&mut self, col: u16, row: u16) -> bool {
        self.core.sel_extend(col, row)
    }

    /// Extend the active selection to viewport cell (col, row).
    pub fn sel_update(&mut self, col: u16, row: u16) {
        self.core.sel_update(col, row);
    }

    /// Select the word under viewport cell (col, row) — a double-click.
    pub fn sel_word(&mut self, col: u16, row: u16) {
        self.core.sel_word(col, row);
    }

    /// Select the whole logical line under viewport cell (col, row) — a
    /// triple-click; a soft-wrapped line comes back whole.
    pub fn sel_line(&mut self, col: u16, row: u16) {
        self.core.sel_line(col, row);
    }

    /// Clear any active selection.
    pub fn sel_clear(&mut self) {
        self.core.sel_clear();
    }

    /// The selected text, or `None` when nothing (non-empty) is selected.
    pub fn sel_text(&self) -> Option<String> {
        self.core.sel_text()
    }
}
