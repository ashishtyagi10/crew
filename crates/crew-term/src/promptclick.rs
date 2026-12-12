//! Option-click on the command line being typed moves the shell's cursor there.
//!
//! A shell edits its line with arrow keys and knows nothing of the mouse, so the click is
//! answered the way iTerm2 and kitty answer it: with as many Left or Right presses as lie
//! between the cursor and the cell clicked. Only on the live input — from the `B` mark
//! (OSC 133, the end of the prompt) to the end of what is typed, soft wraps included — and
//! never on the alternate screen or scrolled back, where a cell is not a place in the line.
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::term::TermMode;

use super::TermCore;

/// A cell as `(absolute line, column)`.
type At = (u64, u16);

impl TermCore {
    /// Arrow presses (negative: Left) that take the shell's cursor to viewport cell
    /// `(col, row)`, or `None` when that cell is not on the command line being typed.
    pub(crate) fn prompt_click(&self, col: u16, row: u16) -> Option<i64> {
        if self.term.mode().contains(TermMode::ALT_SCREEN) || self.display_offset() != 0 {
            return None;
        }
        let begin = self.marks.begin?;
        let p = self.term.grid().cursor.point;
        let cursor = (
            self.screen_line() + p.line.0.max(0) as u64,
            p.column.0 as u16,
        );
        let click = (self.screen_line() + u64::from(row), col);
        plan(
            begin,
            cursor,
            click,
            self.input_end(begin)?,
            self.term.grid().columns(),
        )
    }

    /// One past the last typed character of the input that starts at `begin`, following soft
    /// wraps. `None` when the line cannot be read.
    fn input_end(&self, (bl, bc): At) -> Option<At> {
        let mut abs = bl;
        loop {
            let from = if abs == bl { usize::from(bc) } else { 0 };
            let (text, wrapped) = self.line_text(abs, from, usize::MAX)?;
            if !wrapped {
                return Some((abs, (from + text.trim_end().chars().count()) as u16));
            }
            abs += 1;
        }
    }
}

/// The presses from `cursor` to `click` on an input from `begin` to `end`, `cols` wide.
/// `None` when the click is before the input or past its last line, or the cursor is not on
/// it (a hard line break, as a continuation prompt makes, is not a place arrows cross).
pub(crate) fn plan(begin: At, cursor: At, click: At, end: At, cols: usize) -> Option<i64> {
    let off =
        |(l, c): At| (l as i64 - begin.0 as i64) * cols as i64 + i64::from(c) - i64::from(begin.1);
    if cursor.0 > end.0 {
        return None;
    }
    let end = end.max(cursor);
    let on_input = |a: At| a >= begin && a.0 <= end.0;
    if !on_input(click) || !on_input(cursor) {
        return None;
    }
    Some(off(click).min(off(end)) - off(cursor))
}

#[cfg(test)]
#[path = "promptclick_tests.rs"]
mod tests;
