//! Where a copy-mode key puts the caret: pure motion over a snapshot of the
//! buffer's text, so every vi key is testable without a terminal.
//!
//! Lines are ABSOLUTE numbers (the same numbering `PtyTerm::screen_line`
//! gives), because the caret has to stay on its text while output scrolls the
//! grid under it. The terminal is one grid of fixed-width rows, so a "line"
//! is padded with blanks to the pane's width; the keys treat that padding the
//! way vi treats the end of a line (`$` stops at the last glyph, `w` steps
//! over the blanks).
use crate::copywords::{word_back, word_end, word_next, Walk};
use crew_term::CopySel;

/// A cell in the buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Caret {
    pub line: i64,
    pub col: u16,
}

/// The buffer's text, read one line at a time: the terminal's scrollback and
/// screen in the app, a few strings in a test.
pub(crate) trait Text {
    /// The first and last line the buffer holds.
    fn span(&self) -> (i64, i64);
    /// One line as a char per column; empty outside the buffer.
    fn line(&self, at: i64) -> Vec<char>;
}

/// What the screen shows: the absolute line of its top row, and its height.
/// `H`, `M`, `L` and the half-page keys are measured against it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct View {
    pub top: i64,
    pub rows: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Motion {
    Left,
    Right,
    Up,
    Down,
    WordNext,
    WordBack,
    WordEnd,
    LineStart,
    LineFirstInk,
    LineEnd,
    Top,
    Bottom,
    HalfUp,
    HalfDown,
    ScreenTop,
    ScreenMid,
    ScreenBottom,
}

/// What a copy-mode selection key asks for (`v`, `V`, Ctrl+`v`).
pub(crate) type Kind = CopySel;

/// `c` moved by `m` in `text`, always a cell that exists.
pub(crate) fn step(text: &dyn Text, view: View, c: Caret, m: Motion) -> Caret {
    let (first, last) = text.span();
    let mut w = Walk::new(text);
    let at = |line: i64, col: u16| Caret {
        line: line.clamp(first, last),
        col,
    };
    let half = i64::from(view.rows / 2).max(1);
    let rows = i64::from(view.rows.max(1));
    let moved = match m {
        Motion::Left => at(c.line, w.skip_spacers(c, false)),
        Motion::Right => at(c.line, w.skip_spacers(c, true)),
        Motion::Up => at(c.line - 1, c.col),
        Motion::Down => at(c.line + 1, c.col),
        Motion::LineStart => at(c.line, 0),
        Motion::LineFirstInk => at(c.line, w.first_ink(c.line)),
        Motion::LineEnd => at(c.line, w.last_ink(c.line)),
        Motion::Top => at(first, 0),
        Motion::Bottom => at(last, 0),
        Motion::HalfUp => at(c.line - half, c.col),
        Motion::HalfDown => at(c.line + half, c.col),
        Motion::ScreenTop => at(view.top, c.col),
        Motion::ScreenMid => at(view.top + (rows - 1) / 2, c.col),
        Motion::ScreenBottom => at(view.top + rows - 1, c.col),
        Motion::WordNext => word_next(&mut w, c),
        Motion::WordBack => word_back(&mut w, c),
        Motion::WordEnd => word_end(&mut w, c),
    };
    let width = w.load(moved.line).len().max(1) as u16;
    // Never rest on a wide glyph's second column: that is the glyph's own.
    let col = w.glyph_start(moved.line, moved.col.min(width - 1));
    Caret { col, ..moved }
}

#[cfg(test)]
#[path = "copymotion_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "copywide_tests.rs"]
mod wide_tests;
