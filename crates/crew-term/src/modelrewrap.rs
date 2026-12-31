//! A resize that keeps count of every line, and carries what is tied to one
//! along when the width changes (see `rewrap`).
use alacritty_terminal::grid::{Dimensions, Grid};
use alacritty_terminal::term::cell::Cell;

use super::TermCore;
use crate::rewrap::{Rewrap, Shape};

/// History room while a resize runs: more than any rewrap can fill. It is a
/// limit, not an allocation.
const ROOM: usize = usize::MAX / 4;

impl TermCore {
    /// The shell's screen and its history, whichever screen is up.
    fn shell_grid(&self) -> &Grid<Cell> {
        match self.alt() {
            true => self.term.inactive_grid(),
            false => self.term.grid(),
        }
    }

    /// Let the shell's history grow past the cap, until `fit_history`.
    pub(super) fn shell_room(&mut self) {
        match self.alt() {
            true => self.term.inactive_grid_mut().update_history(ROOM),
            false => self.term.grid_mut().update_history(ROOM),
        }
    }

    /// Resize the grid without losing count of the lines it throws away.
    /// A shorter screen pushes lines into the history and a narrower one makes
    /// more of them, and a full history evicts them where `parse` cannot see,
    /// which would slide every absolute line (`markpos`) by the difference.
    /// So the history gets room, and is cut and counted after. Under a
    /// full-screen program it keeps the room until the shell is back (`parse`):
    /// counting lines then would move the program's own out from under it.
    pub(super) fn resize_marking(&mut self, dims: super::Dims) {
        self.shell_room();
        // The height first, as the grid itself does it: the rows it cuts off
        // the bottom are then gone from the first count, not lines missing
        // from the second one that a blank row could pass for.
        let (cols, rows) = (self.term.columns(), self.term.screen_lines());
        self.term.resize(super::Dims { cols, ..dims });
        if dims.cols != cols || dims.rows < rows {
            let was = Shape::of(self.shell_grid());
            self.term.resize(dims);
            let now = Shape::of(self.shell_grid());
            self.carry(Rewrap::new(self.evicted, was, now));
        }
        if !self.alt() {
            self.fit_history();
        }
    }

    /// Move everything tied to a line of the shell's screen, and leave the
    /// map for what the app holds ([`crate::PtyTerm::take_rewrap`]).
    fn carry(&mut self, map: Rewrap) {
        self.marks.rewrapped(&map);
        self.images
            .retain_mut(|p| map.carry(p.alt, &mut p.line, &mut p.col));
        if self.alt() {
            let shell = self.term.inactive_grid();
            let row = shell.cursor.point.line.0.max(0) as u64;
            self.wipes.shell_line = self.evicted + shell.history_size() as u64 + row;
        }
        self.rewrap = Some(map);
    }
}

impl crate::PtyTerm {
    /// Where lines went in the last [`resize`](crate::TermModel::resize), when
    /// it rewrapped the text or cut rows off. Once: for the app's own line numbers, taken right
    /// after the resize and before anything else is read from the pane.
    pub fn take_rewrap(&mut self) -> Option<Rewrap> {
        self.core.rewrap.take()
    }
}

impl crate::HeadlessTerm {
    /// See [`PtyTerm::take_rewrap`](crate::PtyTerm::take_rewrap).
    pub fn take_rewrap(&mut self) -> Option<Rewrap> {
        self.core.rewrap.take()
    }
}

#[cfg(test)]
#[path = "rewrap_tests.rs"]
mod rewrap_tests;
#[cfg(test)]
#[path = "rewrapmarks_tests.rs"]
mod rewrapmarks_tests;
