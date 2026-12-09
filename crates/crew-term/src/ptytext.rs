//! [`crate::TextRead`] on a live pty (the headless term's is in `modeltext`).
use crate::model::TextRead;
use crate::PtyTerm;

impl PtyTerm {
    /// The screen (or scrollback too) as text, read without moving the view,
    /// and how many lines the cap dropped.
    pub fn buffer_text(&self, read: TextRead) -> (String, usize) {
        self.core.buffer_text(read)
    }
}
