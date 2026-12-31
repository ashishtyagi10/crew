//! Selecting with the mouse in a document being edited: what a press, a
//! click run and a drag do to the caret and the selection's other end. One
//! set of rules for both places a document is edited, a viewer pane
//! ([`crate::viewmouse`]) and a window of its own ([`crate::docwin::mouse`]).
//!
//! Both ends are source bytes ([`super::select`]), so a selection stays on
//! its text whatever scrolls or wraps under it. No mouse selection is copied:
//! in an editor what is selected is often about to be pasted over.
//!
//! **The caret's block shows its markers when the button comes up.** Shown on
//! the press they push the text sideways under a pointer that is held still,
//! and a drag then ends somewhere other than where it points.
use super::caret::{stops, Caret};
use super::ViewPane;
use crate::chatbody::CardLine;
use crate::gridmark::Grain;

/// The word or the line `at` is in or just after, as `[from, to)`; empty when
/// it touches neither. A line leaves its newline out: typed over, it stays a
/// line.
fn run_at(src: &str, at: u32, grain: Grain) -> (u32, u32) {
    let at = at as usize;
    let (Some(before), Some(after)) = (src.get(..at), src.get(at..)) else {
        return (at as u32, at as u32);
    };
    let within = |c: char| match grain {
        Grain::Cell => false,
        // An editor's word, not a terminal's: the `**` round a word is not it.
        Grain::Word if c.is_control() => false,
        Grain::Word => c.is_alphanumeric() || c == '_' || crate::chatwidth::char_w(c) == 0,
        Grain::Line => c != '\n' && c != '\r',
    };
    let len = |c: char| c.len_utf8();
    let back: usize = before
        .chars()
        .rev()
        .take_while(|&c| within(c))
        .map(len)
        .sum();
    let on: usize = after.chars().take_while(|&c| within(c)).map(len).sum();
    ((at - back) as u32, (at + on) as u32)
}

/// Whether the cell drawn at `col` is a character of the file, not a table's
/// rule or the space a line break became.
fn typed_at(line: &CardLine, col: u16) -> bool {
    let mut at = 0;
    line.iter().any(|cell| {
        let here = at == col && cell.src.is_some();
        at += crate::chatwidth::char_w(cell.c) as u16;
        here
    })
}

/// Where the text left of `c` ends, when only hidden markup or the renderer's
/// own cells lie between it and `c`: a drag over a rendered **bold** word ends
/// at the word, not past the `**` nobody saw. Otherwise the byte `c` is on.
fn left_of(lines: &[CardLine], src: &str, c: Caret) -> Option<u32> {
    let line = lines.get(c.row)?;
    let row = stops(line);
    let i = row.iter().position(|&(col, _)| col == c.col)?;
    let at = row[i].1;
    let end = i.checked_sub(1).and_then(|j| {
        if !typed_at(line, row[j].0) {
            return Some(row[j].1);
        }
        let s = row[j].1 as usize;
        let end = s + src.get(s..)?.chars().next()?.len_utf8();
        let gap = src.get(end..at as usize)?;
        gap.starts_with(['*', '_', '~', '`', ']', '\\'])
            .then_some(end as u32)
    });
    Some(end.unwrap_or(at))
}

impl ViewPane {
    /// The button went down on a cell of the text: the caret goes there, and
    /// under Shift the selection is carried to it.
    pub(crate) fn mouse_press(&mut self, (row, col): (usize, u16), shift: bool, cols: u16) {
        self.mouse_reveal(cols);
        self.mouse_held = self.caret.is_some();
        if shift {
            self.mouse_drag((row, col), Grain::Cell, cols);
            self.history.breaks();
        } else {
            self.click_caret(row, col, cols);
        }
    }

    /// The second or third press on one spot: the word or line of the caret
    /// the first one placed. Not of the cell: that click showed the block's
    /// markers, and other text may be under the pointer now.
    pub(crate) fn mouse_run(&mut self, grain: Grain, cols: u16) {
        self.mouse_reveal(cols);
        self.anchor = None;
        self.mouse_home(grain, cols);
    }

    /// The word or line a click run took, and nothing more: that run's press,
    /// or its drag back where it began.
    pub(crate) fn mouse_home(&mut self, grain: Grain, cols: u16) {
        let (Some(src), Some(at)) = (self.source_str(), self.anchor.or(self.caret_at)) else {
            return;
        };
        let (lo, hi) = run_at(src, at, grain);
        self.mouse_held = true;
        self.anchor = (lo < hi).then_some(lo);
        if lo < hi {
            self.stand_at(hi, cols);
        }
    }

    /// The held pointer reached a cell: the selection's end goes there, by
    /// whole words or lines after a click run. The other end is where the
    /// press put the caret.
    pub(crate) fn mouse_drag(&mut self, (row, col): (usize, u16), grain: Grain, cols: u16) {
        self.mouse_held = true;
        self.anchor_here();
        // The last column is as far right as a pointer is ever told to be, so
        // it takes the character there too.
        let col = if col + 1 >= cols { cols } else { col };
        let ends = {
            let cache = self.lines_for(cols);
            let (Some(from), Some(src)) = (self.anchor, self.source_str()) else {
                return;
            };
            let to = super::caretfind::at_cell(&cache.lines, self.scroll + row, col);
            to.and_then(|to| {
                let at = super::caret::offset_at(&cache.lines, to)?;
                Some(if grain != Grain::Cell {
                    let (a, b) = (run_at(src, from, grain), run_at(src, at, grain));
                    if b.0 >= a.0 {
                        (a.0, a.1.max(b.1))
                    } else {
                        (a.1, b.0)
                    }
                } else {
                    // The place the press was on, read off its byte again: a
                    // drag that turns round may have left the end short of it.
                    let press = super::caretfind::find(&cache.lines, from)?;
                    let from = super::caret::offset_at(&cache.lines, press)?;
                    if at >= from {
                        (from, left_of(&cache.lines, src, to)?.max(from))
                    } else {
                        (left_of(&cache.lines, src, press)?.clamp(at, from), at)
                    }
                })
            })
        };
        if let Some((anchor, caret)) = ends {
            self.anchor = Some(anchor);
            self.stand_at(caret, cols);
        }
    }

    /// The button came up, or a key was typed under it. A caret alone also
    /// comes out from under a heading or a search line drawn over its row.
    pub(crate) fn mouse_settle(&mut self, cols: u16, rows: u16) {
        if self.mouse_held {
            self.mouse_reveal(cols);
            if super::select::range(self).is_none() {
                self.scroll_to_caret(rows);
            }
        }
    }

    /// Show the markers of the block the caret is in, its row staying where
    /// it is.
    fn mouse_reveal(&mut self, cols: u16) {
        if !std::mem::take(&mut self.mouse_held) {
            return;
        }
        let was = self.caret.map(|c| c.row);
        if let (Some(at), Some(was)) = (self.caret_at, was) {
            self.reseat(at, was, cols);
        }
    }

    /// Put the caret on byte `at`. The view stays: the pointer is on it.
    fn stand_at(&mut self, at: u32, cols: u16) {
        self.caret_at = Some(at);
        let found = {
            let cache = self.lines_for(cols);
            super::caretfind::find(&cache.lines, at)
        };
        self.caret = found.or(self.caret);
    }
}

#[cfg(test)]
#[path = "mousesel_tests.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "mouseseledge_tests.rs"]
mod edge_tests;
