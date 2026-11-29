//! Where a click in a terminal pane goes when the program asked for the mouse
//! (see [`crate::mousereport`]). The press is checked AFTER crew's own targets
//! (toasts, gutter, docked buttons, the legend row), which sit outside a
//! terminal's content cells or are tested first in `events`, so they still win.
use std::io::Write;

use winit::event::MouseButton;

use crate::app::CrewApp;
use crate::mousereport::{button_code, mod_bits, motion_code, report_for, reports_click};
use crate::pane::PaneContent;

/// A press that went to a program, waiting for its release: the pane, the
/// button code it was sent with, and the cell it landed on (the release goes
/// there if the pointer has left the pane by then).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Held {
    pane: usize,
    code: u8,
    cell: (u16, u16),
}

/// What the routing remembers between events: the press waiting for its
/// release, and the pane and cell the pointer was last over, so a move is
/// reported once per cell crossed rather than once per pixel.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct MouseState {
    held: Option<Held>,
    last: Option<(usize, (u16, u16))>,
    /// The pixel the pointer was last reported at, for programs that set
    /// SGR-Pixels (1016): they hear every pixel moved, not one report a cell.
    last_px: Option<(usize, (u32, u32))>,
}

impl CrewApp {
    /// Report a press of `b` to the program under the cursor, focusing its
    /// pane. False (nothing written) when the cursor is not over a terminal's
    /// content, the program has no mouse mode on, or Shift/Cmd is held — the
    /// caller then runs crew's own click (selection, paste, focus).
    pub(crate) fn report_press(&mut self, b: MouseButton) -> bool {
        let Some(code) = button_code(b) else {
            return false;
        };
        let mods = self.mods.state();
        if mods.super_key() {
            return false;
        }
        let Some((i, col, row)) = self.term_content_cell() else {
            return false;
        };
        let Some(PaneContent::Terminal(t)) = self.panes.get(i).map(|p| &p.content) else {
            return false;
        };
        // A press on the open find bar's own row is the bar's: no selection
        // starts under it and the program is not sent a click.
        if let (MouseButton::Left, Some(f)) = (b, &t.find) {
            if row == f.bar_row(t.pty.display_offset(), self.panes[i].grid.rows) {
                return true;
            }
        }
        let m = t.pty.input_modes();
        if crate::copyguard::mouse_is_local(t) || !reports_click(&m, mods.shift_key()) {
            return false;
        }
        let code = code | mod_bits(mods.alt_key(), mods.control_key());
        self.focus_at_cursor();
        self.drag = None;
        let bytes = report_for(&m, code, (col, row), self.pane_px(i), true);
        crate::scroll::forward_to_program(&mut self.panes[i], &bytes);
        self.mouse.held = Some(Held {
            pane: i,
            code,
            cell: (col, row),
        });
        self.mouse.last = Some((i, (col, row)));
        true
    }

    /// Send the release for a press [`Self::report_press`] reported. True
    /// when `b` ends such a press, so crew's own release (selection copy,
    /// fold toggle, card drop) is skipped for a gesture that was never crew's.
    pub(crate) fn report_release(&mut self, b: MouseButton) -> bool {
        let Some(held) = self.mouse.held else {
            return false;
        };
        if button_code(b) != Some(held.code & 3) {
            return false;
        }
        self.mouse.held = None;
        // Off the pane, the release lands where the drag last was reported.
        let cell = match (self.term_content_cell(), self.mouse.last) {
            (Some((i, col, row)), _) if i == held.pane => (col, row),
            (_, Some((i, cell))) if i == held.pane => cell,
            _ => held.cell,
        };
        // A program that turned the mouse off between press and release
        // gets nothing: it no longer reads reports.
        let m = match self.panes.get(held.pane).map(|p| &p.content) {
            Some(PaneContent::Terminal(t)) => t.pty.input_modes(),
            _ => return true,
        };
        if m.mouse {
            let bytes = report_for(&m, held.code, cell, self.pane_px(held.pane), false);
            if let Some(p) = self.panes.get_mut(held.pane) {
                crate::scroll::forward_to_program(p, &bytes);
            }
        }
        true
    }

    /// Report a pointer move to the program under it, once per cell crossed:
    /// a drag (button held, DECSET 1002 or 1003) to the pane the press went
    /// to, a bare move (1003) to whichever pane it is over. Nothing while
    /// crew's own selection drag is in hand, or with Shift/Cmd held and no
    /// reported button down. True when bytes were written.
    pub(crate) fn report_motion(&mut self) -> bool {
        let here = self.term_content_cell();
        let key = here.map(|(i, col, row)| (i, (col, row)));
        // Under SGR-Pixels a move inside one cell is still news.
        // Only where a program asked for pixels: the conversion walks the
        // pane rects, and a fast mouse over a cell-mode terminal pays nothing.
        let on = self.pixel_mouse_at(here);
        let px = here
            .filter(|_| on)
            .and_then(|(i, ..)| Some((i, self.pane_px(i)?)));
        let moved_px = on && px != self.mouse.last_px;
        if key == self.mouse.last && !moved_px {
            return false;
        }
        self.mouse.last = key;
        self.mouse.last_px = px;
        let Some((i, col, row)) = here else {
            return false;
        };
        let held = self.mouse.held;
        let mods = self.mods.state();
        let free = held.is_none() && (self.drag.is_some() || mods.shift_key());
        if free || mods.super_key() || held.is_some_and(|h| h.pane != i) {
            return false;
        }
        let Some(PaneContent::Terminal(t)) = self.panes.get_mut(i).map(|p| &mut p.content) else {
            return false;
        };
        if crate::copyguard::mouse_is_local(t) {
            return false;
        }
        let m = t.pty.input_modes();
        let bits = mod_bits(mods.alt_key(), mods.control_key());
        let Some(code) = motion_code(&m, held.map(|h| h.code), bits) else {
            return false;
        };
        // Written straight to the program, without the snap to the live
        // bottom a click makes: hovering must not scroll the view.
        let bytes = report_for(&m, code, (col, row), px.map(|p| p.1), true);
        let _ = t.input.write_all(&bytes).and_then(|_| t.input.flush());
        true
    }

    /// Whether the pane under the pointer has SGR-Pixels (1016) on, so a
    /// move within one cell must still be reported.
    pub(crate) fn pixel_mouse_at(&self, here: Option<(usize, u16, u16)>) -> bool {
        let Some((i, ..)) = here else {
            return false;
        };
        matches!(self.panes.get(i).map(|p| &p.content),
            Some(PaneContent::Terminal(t)) if t.pty.input_modes().pixel_mouse)
    }

    /// The terminal pane and cell under the cursor, only inside its grid: a
    /// cursor on the right border or the gutter is not a cell of the program.
    fn term_content_cell(&self) -> Option<(usize, u16, u16)> {
        let (i, col, row) = self.cursor_term_cell()?;
        let g = &self.panes.get(i)?.grid;
        (col < g.cols && row < g.rows).then_some((i, col, row))
    }
}

#[cfg(all(test, unix))]
#[path = "mouseroute_tests.rs"]
pub(crate) mod tests;
