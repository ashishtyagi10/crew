//! crew patch: the blank rows under the cursor are room for a reflow.
//!
//! Upstream anchors a reflow at the bottom of the screen, so a line that wraps
//! pushes the top of the text into the history even when most of the screen
//! under the cursor is empty. Here those blank rows are set aside before the
//! reflow and only what is left of them is put back after it: a narrower screen
//! uses them up first, a wider one gets them back at the bottom. With no blank
//! row under the cursor there is nothing to set aside, and the bottom of the
//! screen holds still as it does upstream, except that `grow_columns` no longer
//! cuts rows of text off the bottom to follow a cursor that is above them.
//!
//! A taller screen keeps to the same rule: with a blank row under the text it gains blank rows,
//! where upstream brought the history down, cleared lines and all.

use crate::index::{Column, Line, Point};

use crate::grid::row::Row;
use crate::grid::{Dimensions, Grid, GridCell};

/// The blank rows set aside, and what the reflow did to the rows of text on the screen. Row
/// indices count from the last row of text up, as the reflow's own do.
pub(super) struct Room {
    blank: usize,
    /// Rows of the screen that hold text (or are above some).
    text: usize,
    /// The saved cursor's row; negative when it is on a blank row under the text.
    saved: i64,
    /// Rows added to, or merged away from, the screen, and how many of them move the saved cursor.
    changed: usize,
    above_saved: usize,
    /// The screen's top row went (some of it, at least) into the row above it, in the history.
    joined: bool,
    /// The scroll offset, and what it takes to keep the first line of a scrolled-back view: the
    /// rows gained or lost by the lines of history from there on.
    view: usize,
    view_moved: i32,
}

impl Room {
    /// Row `i` wrapped once more, onto a new row under it.
    pub(super) fn added(&mut self, i: usize) {
        if i < self.text {
            self.changed += 1;
            self.above_saved += usize::from(i as i64 > self.saved);
        } else if self.in_view(i) {
            self.view_moved += 1;
        }
    }

    /// Row `i` gives cells to the row above it.
    pub(super) fn joins(&mut self, i: usize) {
        self.joined |= i + 1 == self.text;
    }

    /// Row `i` went into the row above it whole.
    pub(super) fn merged(&mut self, i: usize) {
        if i < self.text {
            self.changed += 1;
            self.above_saved += usize::from(i as i64 >= self.saved);
        } else if self.in_view(i) {
            self.view_moved -= 1;
        }
    }

    /// Whether row `i` of the history is on or under the first line of the view.
    fn in_view(&self, i: usize) -> bool {
        i < self.text + self.view
    }

    /// Whether there was a blank row under the cursor.
    pub(super) fn any(&self) -> bool {
        self.blank > 0
    }
}

impl<T: GridCell + Default + PartialEq> Grid<T> {
    /// How many lines of history come down onto the screen when it grows to `target` lines: as many
    /// as there are, up to the lines it gains, when the text or the cursor is on the last row.
    pub(crate) fn pulled(&self, target: usize) -> usize {
        let last = Line(self.lines as i32 - 1);
        if self.cursor.point.line < last && self.raw[last].is_clear() {
            return 0;
        }
        self.history_size().min(target.saturating_sub(self.lines))
    }

    /// Take the blank rows under the cursor off the front of `rows` (bottom row first). Until
    /// they are put back the cursor's line counts as if the text ended the screen.
    pub(super) fn take_room(&mut self, reflow: bool, rows: &mut Vec<Row<T>>) -> Room {
        let from_end = |line: Line| self.lines - line.0 as usize - 1;
        let below = if reflow { from_end(self.cursor.point.line) } else { 0 };
        let blank = rows.iter().take(below).take_while(|row| row.is_clear()).count();
        let saved = from_end(self.saved_cursor.point.line) as i64 - blank as i64;
        rows.drain(..blank);
        self.cursor.point.line += blank;

        Room {
            blank,
            text: self.lines - blank,
            saved,
            changed: 0,
            above_saved: 0,
            joined: false,
            view: self.display_offset,
            view_moved: 0,
        }
    }

    /// After a narrower reflow: the blank rows its new rows did not use, to go back under the text.
    pub(super) fn room_left(&mut self, mut room: Room) -> usize {
        let used = room.changed.min(room.blank);
        if room.any() {
            let off_top = room.changed - used;
            room.view_moved += off_top as i32;
            self.move_saved(room.above_saved as i32 - off_top as i32);
        }
        self.put_back(&room, room.blank - used)
    }

    /// After a wider reflow: the blank rows to put under the text, one more for every row that
    /// merged. One less when the screen's top row joined a line that begins in the history: that
    /// line comes down, or what was on the screen (the cursor, it may be) would go off its top.
    /// None when there were none: the history fills the screen then, as upstream does.
    pub(super) fn room_grown(&mut self, mut room: Room) -> usize {
        if !room.any() {
            return 0;
        }
        let down = usize::from(room.joined);
        room.view_moved -= down as i32;
        self.move_saved(down as i32 - room.above_saved as i32);
        self.put_back(&room, room.blank + room.changed - down)
    }

    fn put_back(&mut self, room: &Room, rows: usize) -> usize {
        self.cursor.point.line -= rows;
        // The live screen stays the live screen; a full one is the reflow's own to anchor.
        if room.any() && room.view > 0 {
            self.display_offset = (room.view as i32 + room.view_moved).max(0) as usize;
        }
        rows
    }

    fn move_saved(&mut self, by: i32) {
        let line = self.saved_cursor.point.line.0 + by;
        self.saved_cursor.point.line = Line(line.clamp(0, self.lines as i32 - 1));
    }
}

/// `point` moved back `by` cells, onto a line of the history if need be. `Point::sub` stops at the
/// screen's first cell, which lost the cursor when its line began in the history.
pub(super) fn back(point: Point, columns: usize, by: usize) -> Point {
    let lines = (by + columns - 1).saturating_sub(point.column.0) / columns;
    let column = (columns + point.column.0 - by % columns) % columns;
    Point::new(point.line - lines, Column(column))
}
