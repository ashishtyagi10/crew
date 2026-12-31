//! What the mouse selected in a transcript, kept on its text.
//!
//! Every other pane made of screen cells selects by those cells
//! ([`crate::gridsel`]), so a scroll drops the selection and a drag cannot go
//! past the edge: a reply taller than its pane could not be selected at all.
//! Here each end is a line of a card ([`End`], held as the line a
//! scrolled-back pane is read at is) and a column. It is lit wherever that line is drawn,
//! and copied from the laid lines, on screen or off.
//!
//! The mark a press leaves is the same thing with no far end yet, which is
//! what a Shift+click carries on from.
//!
//! It lapses, neither lit nor copied, when a card it ends in is gone or the
//! text was laid out some other way since ([`Shape`]).
use crate::chatbody::CardLine;
use crate::chathold::Laid;
use crate::chatmsgs::View;
use crate::chatselend::{End, Spot};
use crate::gridmark::Grain;

/// What decides which words are on which line of a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Shape {
    cols: usize,
    source: bool,
    compact: bool,
}

impl Shape {
    fn of(view: View<'_>, cols: usize) -> Self {
        Self {
            cols,
            source: view.source,
            compact: view.compact,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ChatSel {
    /// Where the press landed.
    from: End,
    /// Where it was carried to; `None` while it is only a mark.
    pub(crate) to: Option<End>,
    /// Whole words or lines at both ends, after a click run.
    pub(crate) grain: Grain,
    /// The button that is making it is still down.
    held: bool,
    shape: Shape,
}

impl ChatSel {
    /// The mark a press at `from` leaves on a transcript drawn at `cols`.
    pub(crate) fn mark(from: End, view: View<'_>, cols: usize) -> Self {
        Self {
            from,
            to: None,
            grain: Grain::Cell,
            held: true,
            shape: Shape::of(view, cols),
        }
    }

    /// Both ends as spots of `l`, the press first; `None` once it lapsed.
    pub(crate) fn ends(&self, l: &Laid<'_>, lines: &[CardLine]) -> Option<(Spot, Spot)> {
        if self.shape != Shape::of(l.view, l.cols) {
            return None;
        }
        let spot = |e: &End| e.spot(l, lines, self.held);
        let from = spot(&self.from)?;
        Some((from, self.to.as_ref().map_or(Some(from), spot)?))
    }

    /// The first and last spot it takes of `lines`, `l`'s own.
    fn span(&self, l: &Laid<'_>, lines: &[CardLine]) -> Option<(Spot, Spot)> {
        let (from, to) = self.ends(l, lines)?;
        if self.grain == Grain::Cell {
            self.to.as_ref()?;
            return Some((from.min(to), from.max(to)));
        }
        // The widening every other pane does, over the two rows that matter.
        let (mut a, mut b) = (from.0.min(to.0), from.0.max(to.0));
        let line = self.grain == Grain::Line;
        let goes_on = |i: usize| lines.get(i).and_then(crate::chatlay::goes_on).is_some();
        if line {
            // A wrapped line is one line, as it is to a terminal.
            while a > 0 && goes_on(a) {
                a -= 1;
            }
            while goes_on(b + 1) {
                b += 1;
            }
        }
        let mut cells = cells_of(lines.get(a)?, 0, l.cols);
        if b > a {
            cells.extend(cells_of(lines.get(b)?, 1, l.cols));
        }
        let cell = |s: Spot| (s.1, u16::from(s.0 > a));
        let ends = match line {
            // The press stays the origin: its line is there, the pointer's
            // may be a blank one.
            true if to.0 < from.0 => ((0, 1), (0, 0)),
            true => ((0, 0), (0, u16::from(b > a))),
            false => (cell(from), cell(to)),
        };
        let sel = crate::gridwiden::widen(&cells, 0, ends.0, ends.1, line)?;
        let spot = |(col, row): (u16, u16)| (if row == 0 { a } else { b }, col);
        let (x, y) = (spot(sel.anchor), spot(sel.cursor));
        Some((x.min(y), x.max(y)))
    }

    /// Light what it takes of `lines`, before they are windowed: wherever a
    /// line is drawn, its wash is.
    pub(crate) fn wash(&self, l: &Laid<'_>, lines: &mut [CardLine]) {
        let Some((first, last)) = self.span(l, lines) else {
            return;
        };
        let bg = crate::gridsel::wash();
        let taken = lines.iter_mut().enumerate().take(last.0 + 1).skip(first.0);
        for (i, line) in taken {
            let cols = crate::chatlay::text_cols(line);
            for (cell, col) in line.iter_mut().zip(cols) {
                if col.is_some_and(|col| (i, col) >= first && (i, col) <= last) {
                    cell.bg = Some(bg);
                }
            }
        }
    }

    /// The text it takes of `lines`, a wrapped line in one piece; `None` when
    /// that is nothing.
    pub(crate) fn text(&self, l: &Laid<'_>, lines: &[CardLine]) -> Option<String> {
        let (first, last) = self.span(l, lines)?;
        let row = |i: usize| -> String {
            let cells = cells_of(&lines[i], 0, l.cols).into_iter();
            let text = crate::chatlay::text_cols(&lines[i]);
            let taken = cells
                .filter(|c| (i, c.col) >= first && (i, c.col) <= last)
                .filter(|c| text.contains(&Some(c.col)));
            let rows = crate::copytext::rows(taken.map(|c| (0, c.col, c.c, c.marks)));
            let ends = rows.get(&0).and_then(|r| {
                let (from, _) = r.first_key_value()?;
                Some((r, *from, *r.last_key_value()?.0))
            });
            ends.map_or_else(String::new, |(r, from, to)| {
                crate::copytext::line(r, from, to)
            })
        };
        let last = last.0.min(lines.len().checked_sub(1)?);
        let rows = (first.0..=last).map(|i| (crate::chatlay::goes_on(&lines[i]), row(i)));
        let text = crate::chatlay::unwrapped(rows);
        (!text.is_empty()).then_some(text)
    }

    /// The button came up: both ends, and from here on the words at them.
    pub(crate) fn let_go(&self, l: &Laid<'_>, lines: &[CardLine]) -> Option<Self> {
        let (from, to) = self.ends(l, lines)?;
        let end = |(at, col): Spot| End::at(l, lines, at, col);
        Some(Self {
            from: end(from)?,
            to: self.to.as_ref().and_then(|_| end(to)),
            held: false,
            ..self.clone()
        })
    }

    /// The streaming card of `who` stamped `was` settled as `ts`.
    pub(crate) fn settled(&mut self, who: &str, was: &str, ts: &str) {
        for end in std::iter::once(&mut self.from).chain(self.to.as_mut()) {
            end.hold.settled(who, was, ts);
        }
    }
}

fn cells_of(line: &CardLine, row: u16, cols: usize) -> Vec<crew_render::CellView> {
    crate::chatplace::line_cells(row, line, cols as u16, Default::default())
}
