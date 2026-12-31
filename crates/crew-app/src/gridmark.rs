//! Where the selection in a pane made of screen cells began, so a Shift+click
//! can carry it on: the counterpart of the mark a terminal keeps in its own
//! model ([`crate::shiftclick`] answers the click for both).
//!
//! The mark is the cell that was pressed and how wide the click run made it,
//! not the ends of the selection it led to: the extension is built again from
//! there, so going back past a double-clicked word keeps the word.
//!
//! Nothing moves a screen cell with its text. A new reply, a fold, a scroll or
//! a new width puts other text under it, and there is no one place all of them
//! pass through, so the mark remembers what was drawn round it
//! ([`Witness`]) and is good only while that still is.
use crew_render::CellView;

use crate::app::CrewApp;
use crate::gridsel::CellSel;
use crate::pane::PaneContent;
use crate::select::Drag;

/// What the selection grows by: the click run that began it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Grain {
    Cell,
    Word,
    Line,
}

/// A row's glyphs and their columns.
type Row = Vec<(u16, char)>;

/// What is drawn on a row, and on the nearest rows with text above and below
/// it. One row is not enough: the blank between two paragraphs looks like any
/// other. Not the whole pane: a clock ticking elsewhere moves nothing here.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Witness {
    here: Row,
    above: Option<(u16, Row)>,
    below: Option<(u16, Row)>,
}

impl Witness {
    fn of(cells: &[CellView], row: u16) -> Self {
        let mut rows = std::collections::BTreeMap::<u16, Row>::new();
        for c in cells.iter().filter(|c| c.c != ' ') {
            rows.entry(c.row).or_default().push((c.col, c.c));
        }
        rows.values_mut().for_each(|r| r.sort_unstable());
        let own = |(r, text): (&u16, &Row)| (*r, text.clone());
        Self {
            here: rows.get(&row).cloned().unwrap_or_default(),
            above: rows.range(..row).next_back().map(own),
            below: rows.range(row.saturating_add(1)..).next().map(own),
        }
    }

    /// Whether `now` is the same place. One neighbour may have changed: the
    /// last line of a reply sits next to a counter that ticks.
    fn stands(&self, now: &Self) -> bool {
        self.here == now.here && (self.above == now.above || self.below == now.below)
    }
}

/// The last press in a pane made of screen cells.
#[derive(Clone, Debug)]
pub(crate) struct GridMark {
    /// The pane's lasting id: indexes shift when one closes or two swap.
    uid: u32,
    /// The cell pressed, `(col, row)`.
    origin: (u16, u16),
    grain: Grain,
    witness: Witness,
}

/// The selection on pane `i` from a press on `origin` to `at`: the cells
/// themselves, or whole words or lines at both ends.
fn reach(
    cells: &[CellView],
    i: usize,
    origin: (u16, u16),
    at: (u16, u16),
    grain: Grain,
) -> Option<CellSel> {
    if grain == Grain::Cell {
        return Some(CellSel {
            pane: i,
            anchor: origin,
            cursor: at,
        });
    }
    crate::gridwiden::widen(cells, i, origin, at, grain == Grain::Line)
}

impl CrewApp {
    /// Leave the mark at `origin` of pane `i`.
    pub(crate) fn grid_mark_at(&mut self, i: usize, origin: (u16, u16), grain: Grain) {
        self.grid_mark = self.panes.get(i).map(|p| GridMark {
            uid: p.uid,
            origin,
            grain,
            witness: Witness::of(&crate::gridsel::own_cells(p, origin), origin.1),
        });
    }

    /// Whether a Shift press on `at` of pane `i` has a mark to extend from:
    /// one in this pane, on text that has not moved, and (in an inbox) in the
    /// card pressed.
    pub(crate) fn grid_mark_holds(&self, i: usize, at: (u16, u16)) -> bool {
        let (Some(m), Some(p)) = (&self.grid_mark, self.panes.get(i)) else {
            return false;
        };
        m.uid == p.uid
            && crate::gridsel::keeps(p, m.origin)(at.0, at.1)
            && m.witness.stands(&Witness::of(
                &crate::gridsel::own_cells(p, m.origin),
                m.origin.1,
            ))
    }

    /// Carry the selection from the mark to `at` of pane `i`. The text may
    /// have moved since the press asked, so it is asked again.
    pub(crate) fn grid_extend(&mut self, i: usize, at: (u16, u16)) {
        if let Some(p) = self.panes.get_mut(i) {
            match &mut p.content {
                PaneContent::Chat(c) if c.sel.is_some() => return c.sel_to(at, p.grid),
                _ => {}
            }
        }
        self.cell_sel = match (&self.grid_mark, self.panes.get(i)) {
            (Some(m), Some(p)) if self.grid_mark_holds(i, at) => {
                let cells = crate::gridsel::own_cells(p, m.origin);
                reach(&cells, i, m.origin, at, m.grain)
            }
            _ => None,
        };
    }

    /// A drag's selection, carried to `at`. False when there is none to
    /// carry: a double click on blank selected nothing and stays inert.
    pub(crate) fn grid_drag(&mut self, drag: &Drag, at: (u16, u16)) -> bool {
        // A Shift press kept the older mark; moving, it is a selection of its own.
        if drag.extend && !drag.moved {
            self.grid_mark_at(drag.pane, drag.anchor, Grain::Cell);
        }
        let Some(p) = self.panes.get(drag.pane) else {
            return false;
        };
        let grain = drag.grain();
        let cells = match grain {
            Grain::Cell => Vec::new(),
            _ => crate::gridsel::own_cells(p, drag.anchor),
        };
        let sel = reach(&cells, drag.pane, drag.anchor, at, grain);
        let some = sel.is_some();
        if some {
            self.cell_sel = sel;
        }
        some
    }
}

#[cfg(all(test, unix))]
#[path = "gridmark_tests.rs"]
pub(crate) mod tests;

#[cfg(all(test, unix))]
#[path = "gridmarkstale_tests.rs"]
mod stale_tests;

#[cfg(all(test, unix))]
#[path = "gridmarkinbox_tests.rs"]
mod inbox_tests;
