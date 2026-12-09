//! The buffer as plain text, read in place: the view never moves, so a
//! script reading a pane does not scroll it under the user, and the cost is
//! the lines read, not a viewport walk.
use alacritty_terminal::grid::Dimensions;

use super::TermCore;

/// What [`TermCore::buffer_text`] reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextRead {
    /// The scrollback above the screen too, not the screen alone.
    pub history: bool,
    /// Join a soft-wrapped row to the next, as the program wrote the line.
    pub unwrap: bool,
    /// Keep at most this many lines, the newest.
    pub cap: usize,
}

impl TermCore {
    /// The text `read` asks for, one row (or with `unwrap` one logical
    /// line) per line, each right-trimmed, blank lines at the end dropped;
    /// and how many lines the cap cut off the front.
    pub(crate) fn buffer_text(&self, read: TextRead) -> (String, usize) {
        let grid = self.term.grid();
        let bottom = self.screen_line() + grid.screen_lines() as u64;
        let top = match read.history {
            true => self.screen_line() - grid.history_size() as u64,
            false => self.screen_line(),
        };
        let (mut lines, mut cur) = (Vec::<String>::new(), String::new());
        for abs in top..bottom {
            let Some((t, wrapped)) = self.line_text(abs, 0, usize::MAX) else {
                break;
            };
            match wrapped && read.unwrap {
                // Mid-line: its trailing spaces are the line's own.
                true => cur.push_str(&t),
                false => {
                    cur.push_str(t.trim_end());
                    lines.push(std::mem::take(&mut cur));
                }
            }
        }
        if !cur.is_empty() {
            lines.push(cur.trim_end().to_string());
        }
        while lines.last().is_some_and(|l| l.is_empty()) {
            lines.pop();
        }
        let dropped = lines.len().saturating_sub(read.cap);
        (lines[dropped..].join("\n"), dropped)
    }
}

impl super::HeadlessTerm {
    /// [`crate::PtyTerm::buffer_text`].
    pub fn buffer_text(&self, read: TextRead) -> (String, usize) {
        self.core.buffer_text(read)
    }
}

#[cfg(test)]
#[path = "modeltext_tests.rs"]
mod tests;
