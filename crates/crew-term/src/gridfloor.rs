//! The smallest grid a terminal can have.
//!
//! A wide character (`日`, most emoji) takes two columns. In a grid of one
//! the core writes past the end of the row when it prints one, and when a
//! pane that already shows one shrinks to that, its reflow carries the
//! character from row to row and never ends, taking gigabytes a second. So
//! no size reaches the core, or the pty that has to agree with it, unfloored.
use alacritty_terminal::term::{MIN_COLUMNS, MIN_SCREEN_LINES};

use crate::model::{Dims, GridSize};

impl GridSize {
    /// The fewest columns and rows a terminal holds.
    pub const MIN: Self = Self {
        cols: MIN_COLUMNS as u16,
        rows: MIN_SCREEN_LINES as u16,
    };

    /// This size, or as near to it as a terminal can be.
    pub fn floored(self) -> Self {
        Self {
            cols: self.cols.max(Self::MIN.cols),
            rows: self.rows.max(Self::MIN.rows),
        }
    }

    /// What the core is built and resized to, floored.
    pub(crate) fn dims(self) -> Dims {
        let s = self.floored();
        Dims {
            cols: s.cols.into(),
            rows: s.rows.into(),
        }
    }
}

#[cfg(test)]
#[path = "gridfloor_tests.rs"]
mod tests;
