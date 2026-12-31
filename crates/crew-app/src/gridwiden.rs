//! The drag after a double or triple click on a pane selected through
//! [`crate::gridsel`] (Far, settings, a composer; a transcript borrows the rule): the
//! ends snap to whole words, or whole lines, as they do in a terminal
//! ([`crate::selrun`] arms the drag; alacritty's selection types do the same
//! for terminal panes).
use crew_render::CellView;

use crate::gridsel::{line_span, word_span, CellSel};

/// The selection a widened drag makes on `pane` when the double (`line`:
/// triple) click landed on `origin` and the pointer is now on `at`, both
/// `(col, row)`: the origin's word (line) joined with the word (line) under
/// the pointer, in reading order.
///
/// The origin span is recomputed from the press cell on every move, never
/// read back from the last selection, so a drag that swings past the word and
/// back still lands on the word. The anchor stays inside it: an inbox keeps
/// to the card the anchor is in (`gridsel::keeps`). A pointer on a separator
/// or a blank row takes just that cell; an origin with no word under it (a
/// double click on blank) selects nothing, as the click did.
pub(crate) fn widen(
    cells: &[CellView],
    pane: usize,
    origin: (u16, u16),
    at: (u16, u16),
    line: bool,
) -> Option<CellSel> {
    let span = |(col, row): (u16, u16)| match line {
        true => line_span(cells, row),
        false => word_span(cells, col, row),
    };
    let (lo, hi) = span(origin)?;
    let row = origin.1;
    // Reading order: rows first, then columns.
    let here = (at.1, at.0);
    let (anchor, cursor) = if here > (row, hi) {
        ((lo, row), (span(at).map_or(at.0, |s| s.1), at.1))
    } else if here < (row, lo) {
        ((hi, row), (span(at).map_or(at.0, |s| s.0), at.1))
    } else {
        ((lo, row), (hi, row))
    };
    Some(CellSel {
        pane,
        anchor,
        cursor,
    })
}

#[cfg(test)]
#[path = "gridwiden_tests.rs"]
mod tests;

// Its Far panes borrow `term_pane`, which spawns `/bin/sh` (no Windows).
#[cfg(all(test, unix))]
#[path = "gridwidenapp_tests.rs"]
mod app_tests;
