//! Mouse text selection: click-drag highlights a range, releasing copies it.
//! Terminal panes select through alacritty's own `Selection` (Alt+drag for a
//! rectangular block); a transcript keeps its own ([`crate::chatsel`]), as does
//! a document being edited, which copies none ([`crate::viewmouse`]); every other
//! pane selects through [`crate::gridsel`], off the rendered cell grid.

use crate::app::CrewApp;
use crate::gridmark::Grain;
use crate::pane::PaneContent;

/// An in-progress drag selection. `anchor` is the cell where the press landed;
/// `moved` flips true once the cursor reaches a different cell, which is what
/// distinguishes a selection drag from a plain click.
#[derive(Clone, Copy)]
pub(crate) struct Drag {
    pub(crate) pane: usize,
    /// The same pane's lasting id: indexes shift when one closes or two swap.
    pub(crate) uid: u32,
    /// The cell the press landed on. [`crate::selrun`] reads it: the presence
    /// of a drag is also the answer to "did that press find content, or the
    /// card's border?".
    pub(crate) anchor: (u16, u16),
    /// The OSC 22 pointer code (`pointer`'s `prog`) reads it: a drag in progress keeps the I-beam.
    pub(crate) moved: bool,
    block: bool,
    /// Armed by a double or triple click ([`crate::selrun`]): the word or
    /// line is already selected, so a move carries its far end and the
    /// model's selection type snaps both ends to whole words or lines.
    pub(crate) widened: bool,
    /// Whole lines (a triple click) rather than words. Terminals keep it in
    /// alacritty's selection type; the other panes read it here.
    line: bool,
    /// The cell the last move reached: a move within it changes nothing,
    /// and a widened drag on a transcript would rebuild its cells for it.
    pub(crate) at: (u16, u16),
    /// The last beat (ms): a scroll, or a tick inside the pane. 0 until a tick.
    pub(crate) beat: u64,
    /// A Shift press on a pane holding a selection or a mark ([`crate::shiftclick`]).
    pub(crate) extend: bool,
    /// The pane's scroll offset the selection's end was last set at.
    pub(crate) off: usize,
}

impl Drag {
    /// What it selects by: whole words or lines once a click run armed it.
    pub(crate) fn grain(&self) -> Grain {
        match (self.widened, self.line) {
            (false, _) => Grain::Cell,
            (true, false) => Grain::Word,
            (true, true) => Grain::Line,
        }
    }

    /// The drag a double/triple click leaves armed on pane `pane`.
    pub(crate) fn widened((pane, uid): (usize, u32), anchor: (u16, u16), line: bool) -> Self {
        Self {
            pane,
            uid,
            anchor,
            moved: false,
            block: false,
            widened: true,
            line,
            at: anchor,
            beat: 0,
            extend: false,
            off: 0,
        }
    }
}

impl CrewApp {
    /// The pane and viewport cell `(col, row)` under the cursor, for *any* pane
    /// kind, or `None` when the cursor isn't over a pane's content area — the
    /// same cell [`Self::cursor_rowcol`] resolves for clicks and hover.
    pub(crate) fn cursor_any_cell(&self) -> Option<(usize, u16, u16)> {
        let i = self.pane_at_cursor()?;
        let (row, col) = self.cursor_rowcol(i)?;
        Some((i, u16::try_from(col).ok()?, u16::try_from(row).ok()?))
    }

    /// As [`Self::cursor_any_cell`], but only when the cursor is over a terminal
    /// pane — used by mouse-wheel forwarding into full-screen programs.
    pub(crate) fn cursor_term_cell(&self) -> Option<(usize, u16, u16)> {
        let (i, col, row) = self.cursor_any_cell()?;
        matches!(self.panes.get(i)?.content, PaneContent::Terminal(_)).then_some((i, col, row))
    }

    /// On left-press: focus whatever is under the cursor and arm a drag
    /// selection from this cell, clearing any prior selection (terminal or
    /// generic; under Shift the one to extend stays). Returns the focused pane index, for double-click handling.
    pub(crate) fn selection_press(&mut self) -> Option<usize> {
        let focused = self.focus_at_cursor();
        let kept = self.cell_sel.take();
        let hit = self.cursor_any_cell();
        self.drop_chat_sels(hit.map(|(i, ..)| i));
        if let Some((pane, col, row)) = hit {
            let block = self.mods.state().alt_key();
            let extend = self.mark_press(pane, (col, row), block);
            self.cell_sel = kept.filter(|s| extend && s.pane == pane);
            self.drag = Some(Drag {
                pane,
                uid: self.panes[pane].uid,
                anchor: (col, row),
                moved: false,
                block,
                widened: false,
                line: false,
                at: (col, row),
                beat: 0,
                extend,
                off: 0,
            });
        }
        focused
    }

    /// Carry the armed drag's selection to viewport `cell` of its pane. The
    /// selection only begins here, once the pointer has left the anchor cell
    /// ([`crate::dragscroll`] decides when), so a click that never moves
    /// stays a click (and toggles zoom, etc.).
    pub(crate) fn drag_extend(&mut self, (col, row): (u16, u16)) {
        let Some(drag) = self.drag else {
            return;
        };
        let first = !drag.moved;
        let Some(p) = self.panes.get_mut(drag.pane) else {
            return;
        };
        if let PaneContent::Terminal(t) = &mut p.content {
            // The press left its mark; a Shift press kept an older one, and
            // the program may have wiped the text either was on.
            if first && !drag.widened && (drag.extend || !t.pty.sel_held()) {
                t.pty.sel_start(drag.anchor.0, drag.anchor.1, drag.block);
            }
            t.pty.sel_update(col, row);
        } else if !crate::viewmouse::drag(p, &drag, (col, row))
            && !self.grid_drag(&drag, (col, row))
        {
            return;
        }
        let off = self.drag_off(drag.pane).unwrap_or(0);
        if let Some(d) = self.drag.as_mut() {
            d.moved = true;
            d.at = (col, row);
            d.off = off;
        }
        self.redraw();
    }

    /// On left-release: if a selection drag actually moved, copy the selected
    /// text (not an edited document's) to the clipboard and report it. True when this release was a
    /// drag-select (so the caller skips click/double-click handling).
    pub(crate) fn selection_release(&mut self) -> bool {
        self.seat_drag();
        let Some(drag) = self.drag.take() else {
            return false;
        };
        self.view_edit_release(drag.pane);
        if !drag.moved {
            if drag.extend {
                return self.shift_click(&drag);
            }
            // Option-click that never became a block selection (`promptclick`).
            // A widened drag is a double click, never one.
            if drag.block && !drag.widened {
                self.prompt_click(drag.pane, drag.anchor);
            }
            return false;
        }
        if let Some(text) = self.pane_selection_text(drag.pane) {
            self.copy_text(text);
        }
        true
    }

    /// The selected text of pane `i`: from the terminal model for terminals, or
    /// from the rendered cell grid for any other pane with a generic selection.
    pub(crate) fn pane_selection_text(&self, i: usize) -> Option<String> {
        let pane = self.panes.get(i)?;
        if let PaneContent::Terminal(t) = &pane.content {
            return t.pty.sel_text();
        }
        if let Some(c) = pane.chat_selected() {
            return c.sel_text(pane.grid.cols);
        }
        let sel = self.cell_sel.as_ref().filter(|s| s.pane == i)?;
        // An inbox's cards: only the inside of the one the drag began in.
        let cells = crate::gridsel::own_cells(pane, sel.anchor);
        let text = crate::gridsel::selection_text(&cells, sel);
        (!text.is_empty()).then_some(text)
    }

    /// Copy `text` to the system clipboard and flash a status line.
    pub(crate) fn copy_text(&mut self, text: String) {
        let n = text.chars().count();
        let said = format!("copied {}", crate::wording::count(n, "char"));
        self.copy_saying(text, said);
    }
}
