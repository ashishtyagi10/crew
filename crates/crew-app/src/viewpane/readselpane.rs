//! The mouse on a document being read: which line of it a cell of the pane
//! is, and what a press, a click run and a drag do to its selection
//! ([`ReadSel`]).
use crew_term::GridSize;

use super::readsel::ReadSel;
use super::{sticky, ViewPane};
use crate::chatlay::{no_line, text_cols};
use crate::chatselend::Spot;
use crate::gridmark::Grain;

impl ViewPane {
    /// The rows the document is drawn on, `(first, how many)`: not the one
    /// the heading above is kept on, nor the search's. `None` when
    /// there is no document.
    fn read_rows(&self, g: GridSize) -> Option<(u16, u16)> {
        if self.source_str().is_none_or(str::is_empty) || g.cols == 0 {
            return None;
        }
        let cache = self.lines_for(g.cols);
        let band = sticky::label_for(&cache.marks, self.scroll).is_some();
        let top = u16::from(band);
        let rows = g.rows.checked_sub(top + u16::from(self.search.is_some()))?;
        (rows > 0 && self.scroll < cache.lines.len()).then_some((top, rows))
    }

    /// The rows a held drag has not left, `(first, end)`.
    pub(crate) fn read_reach(&self, g: GridSize) -> Option<(u16, u16)> {
        let (top, rows) = self.sel.as_ref().and_then(|_| self.read_rows(g))?;
        Some((top, top + rows))
    }

    /// The place nearest `cell` of the grid, `(col, row)`. Under the last line it is that line's end, as
    /// in an editor; past the edge of a window the text goes on beyond, the
    /// column the pointer is on, as in a terminal.
    fn read_spot(&self, (col, row): (u16, u16), g: GridSize) -> Option<Spot> {
        let (top, rows) = self.read_rows(g)?;
        let total = self.lines_for(g.cols).lines.len();
        let end = total.min(self.scroll + usize::from(top + rows));
        let at = self.scroll + usize::from(row.max(top));
        Some(match at < end {
            true => (at, col),
            false if end == total => (end - 1, u16::MAX),
            false => (end - 1, col),
        })
    }

    /// A plain press on `cell`: the mark goes there and the selection goes. On
    /// a row drawn over the document it goes to the nearest line, so a drag
    /// from there is on the text too. False when there is no document.
    pub(crate) fn read_press(&mut self, cell: (u16, u16), g: GridSize) -> bool {
        let at = self.read_spot(cell, g);
        let sel = at.and_then(|at| ReadSel::mark(&self.lines_for(g.cols).lines, at, g.cols));
        self.sel = sel;
        self.sel.is_some()
    }

    /// The second or third press on `cell`: the word or the line there; on
    /// blank there is none, and the press is a plain one. False on what the
    /// viewer wrote itself (the heading it keeps, its search, a server's note,
    /// a word of a gutter): that is the screen's to select.
    pub(crate) fn read_run(&mut self, cell: (u16, u16), g: GridSize, grain: Grain) -> bool {
        let Some((top, rows)) = self.read_rows(g).filter(|_| self.read_press(cell, g)) else {
            return false;
        };
        let at = self.scroll + usize::from(cell.1);
        let own = (top..top + rows).contains(&cell.1)
            && !self.lines_for(g.cols).lines.get(at).is_some_and(no_line)
            && !(grain == Grain::Word && self.in_gutter(at, cell.0, g.cols));
        if !own {
            self.sel = None;
        } else if at < self.lines_for(g.cols).lines.len() {
            self.read_grain(grain);
            if self.read_text(g.cols).is_none() {
                self.read_grain(Grain::Cell);
            }
        }
        own
    }

    /// Whether something is drawn at `col` of line `at` that is no text.
    fn in_gutter(&self, at: usize, col: u16, cols: u16) -> bool {
        let cache = self.lines_for(cols);
        let Some(line) = cache.lines.get(at) else {
            return false;
        };
        let mut x = 0;
        line.iter().zip(text_cols(line)).any(|(cell, text)| {
            let here = x == col && text.is_none() && cell.c != ' ';
            x += crate::chatwidth::char_w(cell.c) as u16;
            here
        })
    }

    fn read_grain(&mut self, grain: Grain) {
        if let Some(s) = &mut self.sel {
            s.grain = grain;
        }
    }

    /// Whether a Shift press has a mark to extend from, on screen or off.
    pub(crate) fn read_holds(&self, g: GridSize) -> bool {
        let stands = |s: &ReadSel| s.stands(&self.lines_for(g.cols).lines, g.cols);
        self.read_rows(g).is_some() && self.sel.as_ref().is_some_and(stands)
    }

    /// Carry the selection to `cell`, on the document or past it.
    pub(crate) fn read_to(&mut self, cell: (u16, u16), g: GridSize) {
        let at = self.read_spot(cell, g);
        if let (Some(at), Some(mut s)) = (at, self.sel.take()) {
            s.carry(&self.lines_for(g.cols).lines, at);
            self.sel = Some(s);
        }
    }

    /// The selected text, whatever of it is on screen.
    pub(crate) fn read_text(&self, cols: u16) -> Option<String> {
        let s = self.sel.as_ref()?;
        s.text(&self.lines_for(cols).lines, cols, self.source_str())
    }
}
