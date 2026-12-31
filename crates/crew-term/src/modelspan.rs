//! The buffer lines a command's output covers, for the app's record of what
//! ran in a pane (`crew-app`'s `cmdspan`): where it starts, where it ends,
//! and the text between.
//!
//! The app used to stamp both edges with `lines_seen`, the bottom of the
//! SCREEN. That is the cursor's line only when the screen is full: in a fresh
//! pane, or after `clear`, every command began and ended on the same line
//! below everything it had printed. The numbers here are the shell's own
//! OSC 133 marks (`markpos`) when it sends them, else the cursor's line.
use super::TermCore;
use crate::markpos::Placed;

/// One past the last line `m` closes, or the first line `m` opens: a cursor
/// mid-line belongs to the output before it, never to what comes after.
fn past(m: &Placed) -> u64 {
    m.line + u64::from(m.col > 0)
}

impl TermCore {
    /// The absolute line the shell's cursor is on. While a full-screen
    /// program is up, the one it was on when the program covered it.
    pub(in crate::model) fn cursor_line(&self) -> u64 {
        match self.alt() {
            true => self.wipes.shell_line,
            false => self.screen_line() + self.term.grid().cursor.point.line.0.max(0) as u64,
        }
    }

    /// Where a command noticed only now began to print. `from_prompt`: it was
    /// started at the shell's prompt, so the shell's `C`, if it sent one, is
    /// its first line however long ago that was. A program another one
    /// started has no mark of its own, and begins where the cursor is.
    pub(crate) fn output_start(&self, from_prompt: bool) -> u64 {
        let mark = self.marks.running().filter(|_| from_prompt);
        mark.map_or_else(|| self.cursor_line(), past)
    }

    /// One past the last line of the output that began at `from` and has just
    /// ended. By now the prompt is on screen as well: the mark says where the
    /// output stopped, and without one the prompt's line (the cursor's) does.
    pub(crate) fn output_end(&self, from: u64) -> u64 {
        let mark = self.marks.closing(from);
        mark.map_or_else(|| self.cursor_line(), past)
    }

    /// The first line nothing has been printed on yet.
    pub(crate) fn unwritten_line(&self) -> u64 {
        let mid = !self.alt() && self.term.grid().cursor.point.column.0 > 0;
        self.cursor_line() + u64::from(mid)
    }

    /// Lines `[from, to)` as text, wrapped rows joined and blank lines at the
    /// end dropped. A prompt drawn on the output's last row is not part of
    /// it. `None` when the scrollback has thrown all of them away.
    pub(crate) fn output_text(&self, from: u64, to: u64) -> Option<String> {
        if to <= self.evicted {
            return None;
        }
        // It can say the output ends above `to`: a rewrap that breaks the row
        // the prompt shares with the output leaves the prompt's rest below.
        let end = self.marks.closing(from).filter(|m| past(m) <= to);
        let (to, tail) = end.map_or((to, 0), |m| (past(m), usize::from(m.col)));
        Some(self.lines_text(from.max(self.evicted), to, tail))
    }
}

impl crate::PtyTerm {
    /// The first line of a command just seen running ([`TermCore::output_start`]).
    pub fn output_start(&self, from_prompt: bool) -> usize {
        self.core.output_start(from_prompt) as usize
    }

    /// One past the last line of the command that began at `from`
    /// ([`TermCore::output_end`]).
    pub fn output_end(&self, from: usize) -> usize {
        self.core.output_end(from as u64) as usize
    }

    /// The first line nothing has been printed on yet.
    pub fn unwritten_line(&self) -> usize {
        self.core.unwritten_line() as usize
    }

    /// Buffer lines `[from, to)` as text; `None` when they have left the
    /// scrollback ([`TermCore::output_text`]).
    pub fn output_text(&self, from: usize, to: usize) -> Option<String> {
        self.core.output_text(from as u64, to as u64)
    }
}

#[cfg(test)]
#[path = "modelspan_tests.rs"]
mod modelspan_tests;
