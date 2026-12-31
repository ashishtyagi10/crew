//! The mouse in a document window: a press, a click run and a held drag over
//! the text. The window has none of the grid's drags, so what is held is kept
//! here; what each does to the text is the document's own
//! ([`crate::viewpane::mousesel`]), as in a viewer pane ([`crate::viewmouse`]).
use crate::gridmark::Grain;
use crate::selrun::{run_on, same_spot, Click};
use crate::viewpane::ViewPane;

/// A cell of the text, `(row, col)`.
type Cell = (usize, u16);

/// A button held on the text.
struct Held {
    /// The cell pressed, and the one last reached.
    from: Cell,
    at: Cell,
    /// What a move selects by.
    grain: Grain,
}

/// A cell as the click run compares them, `(col, row)`.
fn spot((row, col): Cell) -> Option<(u16, u16)> {
    Some((col, u16::try_from(row).unwrap_or(u16::MAX)))
}

#[derive(Default)]
pub(crate) struct Mouse {
    /// The last press, for the next one to be a double or triple click with.
    last: Option<Click>,
    /// The button is down.
    held: Option<Held>,
}

impl Mouse {
    pub(crate) fn press(&mut self, v: &mut ViewPane, at: Cell, shift: bool, cols: u16) {
        if v.caret.is_none() {
            return;
        }
        let grain = match shift {
            true => Grain::Cell,
            false => match run_on(&mut self.last, 0, spot(at), false) {
                1 => Grain::Cell,
                2 => Grain::Word,
                _ => Grain::Line,
            },
        };
        if shift {
            // It extends; it is no click of a run, and starts none.
            self.last = None;
        }
        match grain {
            Grain::Cell => v.mouse_press(at, shift, cols),
            _ => v.mouse_run(grain, cols),
        }
        self.held = Some(Held {
            from: at,
            at,
            grain,
        });
    }

    /// The pointer is over `at`. Whether that moved a held drag.
    pub(crate) fn moved(&mut self, v: &mut ViewPane, at: Cell, cols: u16) -> bool {
        let Some(h) = self.held.as_mut().filter(|h| h.at != at) else {
            return false;
        };
        h.at = at;
        // As in a pane (`viewmouse::drag`): a hand that slips is no drag.
        match h.grain != Grain::Cell && same_spot(spot(h.from), spot(at), false) {
            true => v.mouse_home(h.grain, cols),
            false => v.mouse_drag(at, h.grain, cols),
        }
        true
    }

    /// The button came up, or the window lost the keys and may never hear it.
    pub(crate) fn release(&mut self, v: &mut ViewPane, cols: u16, rows: u16) {
        self.held = None;
        v.mouse_settle(cols, rows);
    }
}

/// The text's cell nearest pixel `(x, y)`, the text starting at `(x0, y0)`: a
/// drag that slips off the page still has an end on it.
pub(super) fn near(
    (x, y): (f32, f32),
    (x0, y0): (f32, f32),
    (cw, ch): (f32, f32),
    grid: crew_term::GridSize,
) -> Cell {
    let at = |px: f32, size: f32, n: u16| ((px / size.max(1.0)).max(0.0) as u16).min(n.max(1) - 1);
    (
        usize::from(at(y - y0, ch, grid.rows)),
        at(x - x0, cw, grid.cols),
    )
}

#[cfg(test)]
#[path = "mouse_tests.rs"]
mod tests;
