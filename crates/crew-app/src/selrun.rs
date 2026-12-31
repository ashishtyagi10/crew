//! The click *run*: what a left press means when it lands soon after the last
//! one on the same pane. Single selects nothing (a drag is armed instead),
//! double takes the word under the cursor, triple the whole line — the gesture
//! every terminal has had for thirty years and crew did not.
//!
//! Split from [`crate::select`], which owns the drag half of the mouse.
use std::time::{Duration, Instant};

use crate::app::CrewApp;
use crate::gridmark::Grain;
use crate::gridsel::CellSel;
use crate::pane::{Pane, PaneContent};
use crate::select::Drag;

/// Max gap between two left clicks on the same spot for the second to
/// continue the run rather than start a new one.
const DOUBLE_CLICK: Duration = Duration::from_millis(400);

/// The longest run a click can reach: single, word, line. A fourth click
/// starts over at single, so a hand resting on the button cycles the gestures
/// instead of sticking on the widest one.
const MAX_RUN: u8 = 3;

/// The last left press, as the next one needs it to tell a run from a new
/// click.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Click {
    at: Instant,
    pane: usize,
    /// The content cell it landed on; `None` on the card's border.
    cell: Option<(u16, u16)>,
    run: u8,
}

/// Whether two presses are on one spot. A hand slips a cell between the clicks
/// of a double click; a Shift+click a cell along (`exact`) is a new end for
/// the selection, not a second click.
pub(crate) fn same_spot(a: Option<(u16, u16)>, b: Option<(u16, u16)>, exact: bool) -> bool {
    match (a, b) {
        (Some(a), Some(b)) if !exact => a.0.abs_diff(b.0) <= 1 && a.1.abs_diff(b.1) <= 1,
        _ => a == b,
    }
}

/// The run length press `now` reaches, given the previous one. One on
/// another pane or another spot, or one that came too late, starts a fresh run.
fn next_run(last: Option<Click>, now: Click, exact: bool) -> u8 {
    match last {
        Some(l)
            if l.pane == now.pane
                && same_spot(l.cell, now.cell, exact)
                && now.at.duration_since(l.at) < DOUBLE_CLICK
                && l.run < MAX_RUN =>
        {
            l.run + 1
        }
        _ => 1,
    }
}

/// The run a press on `cell` of `pane` reaches now, and the press kept in
/// `last` for the next one.
pub(crate) fn run_on(
    last: &mut Option<Click>,
    pane: usize,
    cell: Option<(u16, u16)>,
    exact: bool,
) -> u8 {
    let mut click = Click {
        at: Instant::now(),
        pane,
        cell,
        run: 1,
    };
    click.run = next_run(*last, click, exact);
    *last = Some(click);
    click.run
}

/// The word or `line` of a transcript at `cell`. False on any other text.
fn chat_run(pane: &mut Pane, cell: (u16, u16), line: bool) -> bool {
    let grain = if line { Grain::Line } else { Grain::Word };
    match &mut pane.content {
        PaneContent::Chat(c) => c.sel_run(cell, pane.grid, grain),
        _ => false,
    }
}

impl CrewApp {
    /// What a left press means when it lands on pane `i`, given how recently
    /// the last one did: the click *run*.
    ///
    /// Inside a pane's content, the run is the gesture every terminal has:
    /// once selects nothing (a drag is armed instead), twice selects the word
    /// under the cursor, three times the whole line — and each selection is
    /// copied, the same "select is copy" rule a drag-release follows.
    ///
    /// On a card's **border** — where there is no text to select — a double
    /// click toggles zoom, which is where the gesture moved to when the
    /// content took over the double click. It is also where the convention
    /// puts it: a window's title bar, not its contents.
    ///
    /// A press that armed a fold toggle (`fold_armed`, see `chatfold`) breaks
    /// the run in both directions — folding a card twice must not select or
    /// zoom anything.
    pub(crate) fn click_gesture(&mut self, i: usize, fold_armed: bool) {
        if fold_armed {
            self.last_click = None;
            return;
        }
        // `selection_press` arms a drag exactly when the press found a content
        // cell, so this is also the answer to "was that the border?".
        let cell = self.drag.map(|d| d.anchor);
        let run = run_on(&mut self.last_click, i, cell, self.mods.state().shift_key());
        let Some(cell) = cell else {
            if run == 2 {
                self.toggle_zoom();
            }
            return;
        };
        match run {
            2 => self.select_run(i, cell, false),
            3 => self.select_run(i, cell, true),
            _ => {}
        }
    }

    /// Widen the selection on pane `i` around `cell` to a word (or the whole
    /// `line`) and copy it. Terminals answer through alacritty's own semantic
    /// and line selections, a transcript through its own ([`chat_run`]), every
    /// other pane through [`crate::gridsel`], so the gesture means the same thing on a transcript as on a shell.
    fn select_run(&mut self, i: usize, (col, row): (u16, u16), line: bool) {
        // The drag stays armed, now carrying the word or line: holding the
        // button and moving widens by whole words (lines), as in every
        // terminal. Dropping it here once let the same drag pick the card up
        // (`card_press` takes a press that armed no drag) and swap panes.
        // A jitter inside the word still selects just the word.
        let Some(pane) = self.panes.get_mut(i) else {
            return;
        };
        self.drag = Some(Drag::widened((i, pane.uid), (col, row), line));
        if let PaneContent::Terminal(t) = &mut pane.content {
            if line {
                t.pty.sel_line(col, row);
            } else {
                t.pty.sel_word(col, row);
            }
        } else if !chat_run(pane, (col, row), line) {
            let cells = crate::gridsel::own_cells(pane, (col, row));
            let span = if line {
                crate::gridsel::line_span(&cells, row)
            } else {
                crate::gridsel::word_span(&cells, col, row)
            };
            let Some((lo, hi)) = span else {
                self.cell_sel = None;
                return;
            };
            self.cell_sel = Some(CellSel {
                pane: i,
                anchor: (lo, row),
                cursor: (hi, row),
            });
            let grain = if line { Grain::Line } else { Grain::Word };
            self.grid_mark_at(i, (col, row), grain);
        }
        if let Some(text) = self.pane_selection_text(i) {
            self.copy_text(text);
        }
    }
}

#[cfg(test)]
#[path = "selrun_tests.rs"]
mod tests;

#[cfg(all(test, unix))]
#[path = "selwiden_tests.rs"]
mod widen_tests;
