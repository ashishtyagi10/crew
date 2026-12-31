//! Where a line went when the pane's width changed.
//!
//! crew keeps line numbers for what the grid does not know: the shell's marks
//! (`markpos`), the pictures, the app's record of what ran in a pane. A new
//! width rewraps the text, and each number then names some other line. In a
//! window that tiles itself that is every pane that opens or closes.
//!
//! A rewrap moves rows about but neither makes nor loses a LOGICAL line (rows
//! joined by a soft wrap). So the grid is read before and after as logical
//! lines counted from the oldest row it holds, and a place in it is "that
//! many cells into that logical line", true at any width. The count is only
//! good while no row leaves the top in between: `modelrewrap` gives the
//! history room for the length of the resize and cuts it afterwards.
use alacritty_terminal::grid::{Dimensions, Grid};
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::{Cell, Flags};

/// How the rows of a grid group into logical lines at one width.
#[derive(Debug)]
pub(crate) struct Shape {
    cols: usize,
    rows: usize,
    /// The first row of each logical line, from the oldest row held.
    starts: Vec<usize>,
    /// Rows whose last column is only filler: a wide character did not fit
    /// there and began the next row. It comes and goes with the width.
    short: Vec<usize>,
}

impl Shape {
    pub(crate) fn of(grid: &Grid<Cell>) -> Self {
        let (cols, rows) = (grid.columns(), grid.total_lines());
        let (mut starts, mut short) = (Vec::with_capacity(rows), Vec::new());
        let (oldest, mut joined) = (grid.history_size() as i32, false);
        for r in 0..rows {
            if !joined {
                starts.push(r);
            }
            let last = grid[Line(r as i32 - oldest)][Column(cols - 1)].flags;
            joined = last.contains(Flags::WRAPLINE);
            if joined && last.contains(Flags::LEADING_WIDE_CHAR_SPACER) {
                short.push(r);
            }
        }
        Self {
            cols,
            rows,
            starts,
            short,
        }
    }

    /// Cells of text row `r` holds when its line goes on in the next.
    fn len(&self, r: usize) -> usize {
        self.cols - usize::from(self.short.binary_search(&r).is_ok())
    }

    /// One past the last row of logical line `l`.
    fn end(&self, l: usize) -> usize {
        self.starts.get(l + 1).copied().unwrap_or(self.rows)
    }

    /// The logical line that row `r` is part of, and the cells of it before `col`.
    fn locate(&self, r: usize, col: usize) -> Option<(usize, usize)> {
        if r >= self.rows {
            return None;
        }
        let l = self.starts.partition_point(|&s| s <= r) - 1;
        let before: usize = (self.starts[l]..r).map(|r| self.len(r)).sum();
        // A column past the end of a row that goes on is the next row's first.
        let col = match r + 1 == self.end(l) {
            true => col,
            false => col.min(self.len(r)),
        };
        Some((l, before + col))
    }

    /// The row and column `cells` into logical line `l`. The column runs past
    /// the width when the line's text ends before it.
    fn place(&self, l: usize, mut cells: usize) -> Option<(usize, usize)> {
        let mut r = *self.starts.get(l)?;
        while r + 1 < self.end(l) && cells >= self.len(r) {
            cells -= self.len(r);
            r += 1;
        }
        Some((r, cells))
    }
}

/// One change of width: old places in the buffer to new ones, in absolute
/// lines (`TermCore::screen_line`).
#[derive(Debug)]
pub struct Rewrap {
    /// The absolute line of the oldest row held, the same before and after.
    first: u64,
    was: Shape,
    now: Shape,
}

impl Rewrap {
    pub(crate) fn new(first: u64, was: Shape, now: Shape) -> Self {
        Self { first, was, now }
    }

    /// Where the text at `(line, col)` is now, or `None` when it is gone (a
    /// shorter screen cuts rows off under the cursor). The column can be past
    /// the new width when there is no text there. A line that had left the
    /// scrollback already keeps its number: it is still before all others.
    pub fn at(&self, line: u64, col: u16) -> Option<(u64, u16)> {
        let Some(row) = line.checked_sub(self.first) else {
            return Some((line, col));
        };
        let (l, cells) = self.was.locate(row as usize, col.into())?;
        let (row, col) = self.now.place(l, cells)?;
        Some((self.first + row as u64, col.min(u16::MAX.into()) as u16))
    }

    /// Move a picture anchored at `line` and `col`; `false` when the text it
    /// arrived in is gone. A full-screen program lays out its own again (`alt`).
    pub fn carry(&self, alt: bool, line: &mut u64, col: &mut u16) -> bool {
        let to = if alt {
            Some((*line, *col))
        } else {
            self.at(*line, *col)
        };
        to.inspect(|&at| (*line, *col) = at).is_some()
    }

    /// The line that holds the start of old line `line`; one past the last
    /// line when that is gone.
    pub fn line(&self, line: u64) -> u64 {
        self.at(line, 0).map_or(self.bottom(), |(l, _)| l)
    }

    /// Where a range that ended before old line `end` ends now: a line it
    /// shares with what came after is still in it.
    pub fn end(&self, end: u64) -> u64 {
        let at = self.at(end, 0);
        at.map_or(self.bottom(), |(l, c)| l + u64::from(c > 0))
    }

    fn bottom(&self) -> u64 {
        self.first + self.now.rows as u64
    }
}
