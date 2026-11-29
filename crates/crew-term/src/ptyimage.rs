//! The picture half of a pane's output (what to show and what to drop), and
//! the reads into the scrollback beyond the view: the search, and the row
//! under it. Child module of `pty`, split for the 200-line cap.
use super::*;

impl PtyTerm {
    /// Take the pictures this pane's program asked to show since the last
    /// call. Raw payloads: decoding one on this thread would freeze the grid.
    pub fn take_images(&mut self) -> Vec<crate::model::PlacedImage> {
        self.core.take_images()
    }

    /// Take the pictures the program dropped since the last call (`clear`,
    /// the alternate screen, a kitty delete). Apply before `take_images`'.
    pub fn take_image_wipes(&mut self) -> Vec<crate::ImageWipe> {
        self.core.take_image_wipes()
    }

    /// The newest logical line at or above depth `from` (lines above the
    /// screen's bottom row) that `hit` accepts, as the depth of its top row.
    /// Reads the grid in one pass without moving the view (see `modelscroll`).
    pub fn find_back(&self, from: usize, hit: &mut dyn FnMut(&str) -> bool) -> Option<usize> {
        self.core.find_back(from, hit)
    }

    /// Every match of `query` in the buffer, newest first (see `modelfind`).
    pub fn find_all(&self, query: &str) -> Vec<crate::FindSpan> {
        self.core.find_all(query)
    }

    /// The line just under the viewport, as row `rows` (one past the last);
    /// `None` at the live bottom. See `modelscroll`.
    pub fn row_below(&mut self, focused: bool) -> Option<Vec<RenderCell>> {
        self.core.row_below(focused)
    }
}

/// The copy-output hook (Cmd+Shift+C), here for `pty.rs`'s 200-line cap.
impl PtyTerm {
    /// What the last finished command (or, scrolled back, the one on view)
    /// printed, by the shell's own marks (see [`crate::CommandOutput`]).
    pub fn command_output(&self) -> Result<crate::CommandOutput, crate::OutputErr> {
        self.core.command_output()
    }
}

/// Copy mode's reads and its selection (see `copyterm`), here for the cap.
impl PtyTerm {
    /// The grid's width in columns.
    pub fn copy_cols(&self) -> u16 {
        self.core.copy_cols()
    }

    /// The first and last grid lines the buffer holds.
    pub fn copy_span(&self) -> (i32, i32) {
        self.core.copy_span()
    }

    /// Grid line `line` as one char per column; empty outside the buffer.
    pub fn copy_line(&self, line: i32) -> Vec<char> {
        self.core.copy_line(line)
    }

    /// The program's cursor as a grid line and column.
    pub fn copy_cursor(&self) -> (i32, u16) {
        self.core.copy_cursor()
    }

    /// Select between two grid points, inclusive, in the shape `kind` says.
    pub fn copy_select(&mut self, kind: crate::CopySel, from: (i32, u16), to: (i32, u16)) {
        self.core.copy_select(kind, from, to);
    }
}
