//! What the mouse selected in a document being read, kept on its text: the
//! transcript's rule ([`crate::chatsel`]) for the viewer.
//!
//! Screen cells ([`crate::gridsel`]) are the wrong thing to hold it by. A drag
//! could not go past the pane's edge, the wheel dropped the selection, and a
//! key that scrolled left the wash where it was, over other words, which the
//! next copy then took.
//!
//! Each end is a line of the laid document and a column. Nothing moves a line
//! but laying the document out again (a width, `s`, `v`, a gutter, a reload),
//! and the selection lapses, neither lit nor copied, unless there are as many
//! lines as there were and those at its ends read the same. A document being EDITED selects by source bytes instead
//! ([`super::mousesel`]).
use crew_render::CellView;

use crate::chatbody::{CardCell, CardLine};
use crate::chatlay::{goes_on, no_line, text_cols, unwrapped};
use crate::chatselend::Spot;
use crate::gridmark::Grain;

/// One end, and the line it was put on as it read then.
#[derive(Clone, Debug, PartialEq, Eq)]
struct End {
    at: Spot,
    words: String,
}

impl End {
    fn new(lines: &[CardLine], at: Spot) -> Option<Self> {
        let words = lines.get(at.0)?.iter().map(|c| c.c).collect();
        Some(Self { at, words })
    }

    fn spot(&self, lines: &[CardLine]) -> Option<Spot> {
        let now = lines.get(self.at.0)?.iter().map(|c| c.c);
        now.eq(self.words.chars()).then_some(self.at)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ReadSel {
    /// Where the press landed.
    from: End,
    /// Where it was carried to; `None` while it is only a mark.
    to: Option<End>,
    /// Whole words or lines at both ends, after a click run.
    pub(super) grain: Grain,
    /// The width and the number of lines it was made on.
    cols: u16,
    total: usize,
}

impl ReadSel {
    /// The mark a press at `at` leaves on `lines`, laid out at `cols`.
    pub(super) fn mark(lines: &[CardLine], at: Spot, cols: u16) -> Option<Self> {
        Some(Self {
            from: End::new(lines, at)?,
            to: None,
            grain: Grain::Cell,
            cols,
            total: lines.len(),
        })
    }

    pub(super) fn carry(&mut self, lines: &[CardLine], at: Spot) {
        self.to = End::new(lines, at).or(self.to.take());
    }

    /// Whether `lines` still are what it was made on.
    pub(super) fn stands(&self, lines: &[CardLine], cols: u16) -> bool {
        self.ends(lines, cols).is_some()
    }

    fn ends(&self, lines: &[CardLine], cols: u16) -> Option<(Spot, Option<Spot>)> {
        if (self.cols, self.total) != (cols, lines.len()) {
            return None;
        }
        let from = self.from.spot(lines)?;
        Some(match &self.to {
            Some(to) => (from, Some(to.spot(lines)?)),
            None => (from, None),
        })
    }

    fn span(&self, lines: &[CardLine], cols: u16) -> Option<(Spot, Spot)> {
        let ends = self.ends(lines, cols)?;
        crate::laidspan::span(lines, cols.into(), ends, self.grain)
    }

    /// Light what it takes of `out`, the cells of a window whose first row is
    /// line `top`.
    pub(super) fn wash(&self, out: &mut [CellView], lines: &[CardLine], cols: u16, top: usize) {
        let Some((first, last)) = self.span(lines, cols) else {
            return;
        };
        let bg = crate::gridsel::wash();
        // The cells come row by row: a row's own columns are asked for once.
        let mut row = (usize::MAX, Vec::new());
        for cell in out {
            let at = top + usize::from(cell.row);
            if at < first.0 || at > last.0 {
                continue;
            }
            if row.0 != at {
                row = (at, lines.get(at).map_or(Vec::new(), text_cols));
            }
            let spot = (at, cell.col);
            if spot >= first && spot <= last && row.1.contains(&Some(cell.col)) {
                cell.bg = bg;
            }
        }
    }

    /// The text it takes, a wrapped line in one piece, as the file `src` has
    /// it: a tab is a tab. `None` when that is nothing.
    pub(super) fn text(&self, lines: &[CardLine], cols: u16, src: Option<&str>) -> Option<String> {
        let (first, last) = self.span(lines, cols)?;
        let taken = lines.iter().enumerate().take(last.0 + 1).skip(first.0);
        let mut rows: Vec<(Option<usize>, String)> = Vec::new();
        // Blank cells the row above was drawn with, up to its wrap.
        let mut blanks = 0;
        // A tab may be cut by the wrap, its last columns on the next row.
        let mut in_tab = false;
        for (i, line) in taken.filter(|(_, line)| !no_line(line)) {
            let cells: Vec<&CardCell> = line
                .iter()
                .zip(text_cols(line))
                .filter(|(_, col)| col.is_some_and(|c| (i, c) >= first && (i, c) <= last))
                .map(|(cell, _)| cell)
                .collect();
            let on = goes_on(line);
            if let (None, Some((_, above))) = (on, rows.last_mut()) {
                above.truncate(above.trim_end().len());
                in_tab = false;
            }
            // Of the blanks before a wrap, those not drawn are owed.
            rows.push((
                on.map(|n| n.saturating_sub(blanks)),
                said(&cells, src, &mut in_tab),
            ));
            let blank = |c: &&&CardCell| c.c.is_whitespace();
            blanks = cells.iter().rev().take_while(blank).count();
        }
        let text = unwrapped(rows.into_iter());
        let text = text.trim_end_matches([' ', '\t']);
        (!text.is_empty()).then(|| text.to_string())
    }
}

/// `cells` as the file has them: a tab is drawn as spaces, and `/invisibles`
/// draws a mark where the file has a blank.
fn said(cells: &[&CardCell], src: Option<&str>, in_tab: &mut bool) -> String {
    let own = |at: u32| src?.get(at as usize..)?.chars().next();
    let mut out = String::new();
    for cell in cells {
        let real = cell.src.and_then(own);
        // The rest of a tab's columns are no byte of the file.
        if *in_tab && cell.src.is_none() {
            continue;
        }
        *in_tab = real == Some('\t');
        match real {
            // The place a blank line, or a line's `\r`, is drawn at.
            Some('\n' | '\r') => {}
            c => out.push(c.unwrap_or(cell.c)),
        }
    }
    out
}

#[cfg(test)]
#[path = "readsel_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "readselrows_tests.rs"]
mod rows_tests;
