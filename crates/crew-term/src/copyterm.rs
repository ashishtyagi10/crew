//! What copy mode (`crew-app`'s `copymode`) needs from the grid that the
//! mouse never did: a line's text by its grid number, wherever it sits in the
//! scrollback, and a selection placed by grid points rather than by the cell a
//! pointer is over.
//!
//! The viewport-cell helpers in `modelsel` clamp to the visible rows, which is
//! right for a drag and wrong here: a keyboard selection's anchor is often
//! scrolled out of view, and clamping it would move it. Lines are grid lines
//! (`0` is the live screen's top row, scrollback is negative), the same
//! numbering [`crate::FindSpan`] uses.
use super::*;
use alacritty_terminal::term::cell::Flags as CellFlags;

/// The shape of a keyboard selection, one per key: `v`, `V`, Ctrl+`v`.
/// Alacritty's own types do the extraction, so a line selection follows a wrap
/// to its real end and a block copies a rectangle, exactly as a mouse drag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopySel {
    Char,
    Line,
    Block,
}

/// What [`PtyTerm::copy_line`](crate::PtyTerm::copy_line) puts in the column a
/// wide glyph's second half covers. Not a character a program prints (a Unicode
/// noncharacter), so copy mode can tell a spacer from a blank and let the
/// caret step over it.
pub const COPY_SPACER: char = '\u{fdd0}';

impl TermCore {
    /// The grid's width in columns.
    pub(crate) fn copy_cols(&self) -> u16 {
        self.term.grid().columns() as u16
    }

    /// The first and last grid lines the buffer holds (scrollback top, screen
    /// bottom).
    pub(crate) fn copy_span(&self) -> (i32, i32) {
        let g = self.term.grid();
        (-(g.history_size() as i32), g.screen_lines() as i32 - 1)
    }

    /// Grid line `line` as one char per column. A wide glyph's second
    /// column reads as [`COPY_SPACER`], so columns stay what the caret counts.
    pub(crate) fn copy_line(&self, line: i32) -> Vec<char> {
        let (first, last) = self.copy_span();
        if line < first || line > last {
            return Vec::new();
        }
        let g = self.term.grid();
        (0..g.columns())
            .map(|c| {
                let cell = &g[Point::new(Line(line), Column(c))];
                match cell.flags.contains(CellFlags::WIDE_CHAR_SPACER) {
                    true => COPY_SPACER,
                    false => cell.c,
                }
            })
            .collect()
    }

    /// The program's cursor, as a grid line and column: where the caret starts
    /// (the cursor is on the live screen whatever the view shows).
    pub(crate) fn copy_cursor(&self) -> (i32, u16) {
        let p = self.term.grid().cursor.point;
        (p.line.0, p.column.0 as u16)
    }

    /// Select from `from` to `to`, both inclusive, whichever end is first.
    ///
    /// The sides follow the direction for the reason `sel_update` gives:
    /// `to_range` keeps the sides when it swaps a backward selection, so a
    /// fixed pair would drop a character off each end.
    pub(crate) fn copy_select(&mut self, kind: CopySel, from: (i32, u16), to: (i32, u16)) {
        let pt = |(l, c): (i32, u16)| Point::new(Line(l), Column(c as usize));
        let (a, b) = (pt(from), pt(to));
        let ty = match kind {
            CopySel::Char => SelectionType::Simple,
            CopySel::Line => SelectionType::Lines,
            CopySel::Block => SelectionType::Block,
        };
        let (first, last) = if b < a {
            (Side::Right, Side::Left)
        } else {
            (Side::Left, Side::Right)
        };
        let mut sel = Selection::new(ty, a, first);
        sel.update(b, last);
        self.term.selection = Some(sel);
        self.sel_anchor = Some(modelsel::Anchor::new(a, ty));
    }
}

#[cfg(test)]
#[path = "copyterm_tests.rs"]
mod copyterm_tests;
