//! The shell has a terminal pane back: the one place both signals of that
//! land (the foreground job returning to the shell, polled once a second,
//! and the prompt's OSC 133 `A` mark, read as it arrives).
//!
//! Both closed the running command's span and nothing else, so a program
//! that died with mouse reporting on kept it on at the prompt: every wheel
//! tick and click typed a mouse report into the command line, and every
//! pane switch an `ESC [ I`; one that died with the cursor hidden left the
//! prompt with no cursor. Now they also drop the input modes the program
//! left behind and show the cursor (`PtyTerm::release_leftover_modes`).
use crate::pane::TermPane;

impl TermPane {
    /// Where the open span's output ends, now that its command has: the one
    /// answer for all three signals of it (`D`, `A` and the poll).
    pub(crate) fn span_end(&self) -> usize {
        let open = self.spans.recent().next().map_or(0, |s| s.from);
        self.pty.output_end(open)
    }

    fn close_span(&mut self, ms: u64) {
        let at = self.span_end();
        self.spans.close_at(at, ms);
    }

    /// What `span`'s command printed; `None` when its lines have left the
    /// scrollback. A command still running ends at the screen's last line.
    pub(crate) fn span_text(&self, span: &crate::cmdspan::Span) -> Option<String> {
        let (from, to) = crate::cmdspan::Spans::range(span, self.pty.lines_seen());
        self.pty.output_text(from, to)
    }

    /// Close the command's span (time `ms`), drop the
    /// mouse and focus reporting it left switched on, and show the cursor it hid.
    /// The program is gone, so what it said it was doing (OSC 7501
    /// `working`/`blocked`) goes too; the prompt's `A` does this in crew-term.
    pub(crate) fn shell_back(&mut self, ms: u64) {
        self.close_span(ms);
        self.pty.release_leftover_modes();
        self.pty.status_program_ended();
    }

    /// A command `name` took the foreground (noticed at time `ms`):
    /// open its span. Started from the prompt (`cmd` still `None`), it is
    /// someone using the pane again, so the last program's `done`/`error`
    /// go: a record speaks over the screen, and a stale `done` would hide
    /// the new program's questions from the blocked check and auto-focus.
    /// One program handing the foreground to another keeps them.
    pub(crate) fn command_started(&mut self, name: String, ms: u64) {
        // A mark opens one command only. A shell that sends none can take over
        // from one that did (`exec fish`), whose last `C` is never closed.
        let marked = self.pty.output_start(self.cmd.is_none());
        let taken = self.spans.recent().any(|s| s.from == marked);
        let at = self.pty.output_start(self.cmd.is_none() && !taken);
        if self.cmd.is_none() {
            self.pty.status_acknowledge();
        }
        self.spans.started(name, at, ms);
    }

    /// [`Self::shell_back`] at the prompt's OSC 133 `A` mark: the kitty
    /// keyboard flags stay, since a shell may have pushed its own just before
    /// (fish 4); a dead program's were popped in-stream at the same mark.
    pub(crate) fn prompt_back(&mut self, ms: u64) {
        self.close_span(ms);
        self.pty.release_prompt_leftovers();
    }
}

#[cfg(test)]
#[path = "shellback_tests.rs"]
mod tests;
