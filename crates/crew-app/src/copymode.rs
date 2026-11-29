//! Copy mode: a keyboard caret in a terminal pane's grid, with vi keys to
//! move it and select, and `y` to copy (WezTerm's CopyMode, tmux's
//! copy-mode). Until now a selection was mouse-only, so reaching a line a
//! screen back meant dragging while the wheel scrolled.
//!
//! The caret and the selection's anchor are ABSOLUTE lines
//! ([`crew_term::PtyTerm::screen_line`] plus the grid line), not grid lines:
//! output shifts every grid line, and a grid-numbered caret would slide off the
//! text it was on while a build printed. The selection itself is alacritty's,
//! so it draws in the colour a mouse selection does and `sel_text` extracts it.
//!
//! This file is the state and what it does to the terminal; the keys are in
//! [`crate::copymodekeys`], the caret and legend in [`crate::copymodedraw`].
use crate::copymotion::{step, Caret, Kind, Motion, Text, View};
use crew_term::PtyTerm;

/// One pane's copy mode: where the caret is, and the selection if one has
/// been started (its shape and the end that stays put).
#[derive(Debug)]
pub(crate) struct CopyMode {
    pub caret: Caret,
    pub sel: Option<(Kind, Caret)>,
    /// What the buffer was when the mode began ([`crate::copyguard`]).
    pub base: crate::copyguard::Base,
}

/// The terminal's whole buffer as [`Text`], in absolute lines.
struct Buffer<'a>(&'a PtyTerm);

impl Text for Buffer<'_> {
    fn span(&self) -> (i64, i64) {
        let (a, b) = self.0.copy_span();
        let at = self.0.screen_line() as i64;
        (at + i64::from(a), at + i64::from(b))
    }

    fn line(&self, at: i64) -> Vec<char> {
        let grid = at - self.0.screen_line() as i64;
        i32::try_from(grid).map_or_else(|_| Vec::new(), |g| self.0.copy_line(g))
    }
}

impl CopyMode {
    /// Copy mode on `pty`, the caret on the program's cursor.
    pub(crate) fn enter(pty: &mut PtyTerm, rows: u16) -> Self {
        let (line, col) = pty.copy_cursor();
        let m = Self {
            caret: Caret {
                line: pty.screen_line() as i64 + i64::from(line),
                col,
            },
            sel: None,
            base: crate::copyguard::Base::of(pty),
        };
        m.reveal(pty, rows);
        m
    }

    /// The grid line of an absolute one, held inside the buffer: a caret or
    /// anchor whose line has since left a full scrollback sits on its top.
    fn grid(pty: &PtyTerm, line: i64) -> i32 {
        let (first, last) = pty.copy_span();
        (line - pty.screen_line() as i64).clamp(first.into(), last.into()) as i32
    }

    /// Where the viewport's top row sits, for `H`, `M`, `L`.
    pub(crate) fn view(pty: &PtyTerm, rows: u16) -> View {
        View {
            top: pty.screen_line() as i64 - pty.display_offset() as i64,
            rows,
        }
    }

    /// The caret's row in the viewport, `None` when it is scrolled out.
    pub(crate) fn row(&self, pty: &PtyTerm, rows: u16) -> Option<u16> {
        let row = self.caret.line - Self::view(pty, rows).top;
        u16::try_from(row).ok().filter(|r| *r < rows)
    }

    /// Hold the caret and the anchor inside the buffer. A full scrollback
    /// drops its oldest lines as output arrives, and a line number that was
    /// there a moment ago then names nothing: it sits on the new top instead.
    pub(crate) fn clamp(&mut self, pty: &PtyTerm) {
        let (first, last) = Buffer(pty).span();
        let hold = |c: &mut Caret| c.line = c.line.clamp(first, last);
        hold(&mut self.caret);
        if let Some((_, anchor)) = &mut self.sel {
            hold(anchor);
        }
    }

    /// Move the caret, carry the selection with it, and keep it in view.
    pub(crate) fn go(&mut self, pty: &mut PtyTerm, rows: u16, m: Motion) {
        self.clamp(pty);
        self.caret = step(&Buffer(pty), Self::view(pty, rows), self.caret, m);
        self.reveal(pty, rows);
        self.paint(pty);
    }

    /// `v`, `V` or Ctrl+`v`: start a selection of that shape at the caret,
    /// change the shape of the one under way, or end it when the key is the
    /// shape already on (a second `v`).
    pub(crate) fn select(&mut self, pty: &mut PtyTerm, kind: Kind) {
        self.sel = match self.sel {
            Some((k, _)) if k == kind => None,
            Some((_, anchor)) => Some((kind, anchor)),
            None => Some((kind, self.caret)),
        };
        match self.sel {
            Some(_) => self.paint(pty),
            None => pty.sel_clear(),
        }
    }

    /// Scroll the scrollback just far enough that the caret is on screen: a
    /// caret above the top brings its line in as the top row, one below the
    /// bottom as the last.
    fn reveal(&self, pty: &mut PtyTerm, rows: u16) {
        let row = self.caret.line - Self::view(pty, rows).top;
        match row {
            r if r < 0 => pty.scroll(-r as i32),
            r if r >= i64::from(rows) => pty.scroll(-(r - i64::from(rows) + 1) as i32),
            _ => {}
        }
    }

    /// Make the terminal's selection span anchor to caret.
    fn paint(&self, pty: &mut PtyTerm) {
        if let Some((kind, anchor)) = self.sel {
            let end = |c: Caret| (Self::grid(pty, c.line), c.col);
            pty.copy_select(kind, end(anchor), end(self.caret));
        }
    }

    /// Leave: the selection goes and the view returns to the live bottom, as
    /// it was when you started reading.
    pub(crate) fn leave(pty: &mut PtyTerm) {
        pty.sel_clear();
        pty.scroll_to_bottom();
    }
}

#[cfg(all(test, unix))]
#[path = "copymode_tests.rs"]
mod tests;
