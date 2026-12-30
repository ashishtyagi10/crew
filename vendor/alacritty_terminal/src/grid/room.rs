//! crew patch: the blank rows under the cursor are room for a reflow.
//!
//! Upstream anchors a reflow at the bottom of the screen, so a line that wraps
//! pushes the top of the text into the history even when most of the screen
//! under the cursor is empty. Here those blank rows are set aside before the
//! reflow and only what is left of them is put back after it: a narrower screen
//! uses them up first, a wider one gets them back at the bottom. With no blank
//! row under the cursor nothing here changes anything.

use crate::index::{Column, Line, Point};

use crate::grid::row::Row;
use crate::grid::{Grid, GridCell};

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
    /// The scroll offset of a view that ends among the blank rows: it stays.
    view: Option<usize>,
}

impl Room {
    /// Row `i` wrapped once more, onto a new row under it.
    pub(super) fn added(&mut self, i: usize) {
        if i < self.text {
            self.changed += 1;
            self.above_saved += usize::from(i as i64 > self.saved);
        }
    }

    /// Row `i` went into the row above it whole.
    pub(super) fn merged(&mut self, i: usize) {
        if i < self.text {
            self.changed += 1;
            self.above_saved += usize::from(i as i64 >= self.saved);
        }
    }

    /// Whether there was a blank row under the cursor.
    pub(super) fn any(&self) -> bool {
        self.blank > 0
    }
}

impl<T: GridCell + Default + PartialEq> Grid<T> {
    /// Take the blank rows under the cursor off the front of `rows` (bottom row first). Until
    /// they are put back the cursor's line counts as if the text ended the screen.
    pub(super) fn take_room(&mut self, reflow: bool, rows: &mut Vec<Row<T>>) -> Room {
        let from_end = |line: Line| self.lines - line.0 as usize - 1;
        let below = if reflow { from_end(self.cursor.point.line) } else { 0 };
        let blank = rows.iter().take(below).take_while(|row| row.is_clear()).count();
        let saved = from_end(self.saved_cursor.point.line) as i64 - blank as i64;
        rows.drain(..blank);
        self.cursor.point.line += blank;

        let view = (self.display_offset < blank).then_some(self.display_offset);
        self.display_offset = self.display_offset.saturating_sub(blank);

        Room { blank, text: self.lines - blank, saved, changed: 0, above_saved: 0, view }
    }

    /// After a narrower reflow: the blank rows its new rows did not use, to go back under the text.
    pub(super) fn room_left(&mut self, room: &Room) -> usize {
        let used = room.changed.min(room.blank);
        if room.any() {
            let off_top = room.changed - used;
            self.move_saved(room.above_saved as i32 - off_top as i32);
        }
        self.put_back(room, room.blank - used)
    }

    /// After a wider reflow: the blank rows to put under the text, one more for every row that
    /// merged. None when there were none: the history fills the screen then, as upstream does.
    pub(super) fn room_grown(&mut self, room: &Room) -> usize {
        if !room.any() {
            return 0;
        }
        self.move_saved(-(room.above_saved as i32));
        self.put_back(room, room.blank + room.changed)
    }

    fn put_back(&mut self, room: &Room, rows: usize) -> usize {
        self.cursor.point.line -= rows;
        self.display_offset = room.view.unwrap_or(self.display_offset + rows);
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
