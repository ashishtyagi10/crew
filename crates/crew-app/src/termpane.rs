//! A terminal pane's own state (its pty, writer and what crew tracks about
//! the program running in it), apart from the pane kinds in [`crate::pane`].
use std::io::Write;

use crew_term::PtyTerm;

/// Raw terminal pane: owns its PTY and writer.
pub struct TermPane {
    pub pty: PtyTerm,
    pub input: Box<dyn Write + Send>,
    /// The foreground command (e.g. `claude`), shown beside the directory in
    /// the title; `None` when idle. Refreshed ~1×/s by `poll_panes`.
    pub cmd: Option<String>,
    /// When `cmd` started — gates "command finished" on a minimum runtime.
    pub cmd_since: Option<std::time::Instant>,
    /// The blocked-on-a-human detector: tail stability plus the last
    /// prompt-match verdict, stepped ~1×/s by [`crate::blocked::observe`].
    pub tail: crate::blocked::TailWatch,
    /// Lines this buffer held when you last read it — [`crate::unread`]'s
    /// boundary and the card's `N new` base. Follows the tail while focused
    /// at the live bottom, stamped when you type or scroll back down.
    pub read_at: usize,
    /// Each command's output span ([`crate::cmdspan`]), for `/out`.
    pub spans: crate::cmdspan::Spans,
    /// Pictures this pane's program asked to show ([`crate::termimg`]).
    pub(crate) images: crate::termimg::TermImages,
    /// The caret's fading streak ([`crate::cursortrail`]), fed only while
    /// focused, so an unfocused program moving its cursor costs no frame.
    pub(crate) trail: crate::cursortrail::Trail,
    /// The Cmd+F find bar, while open ([`crate::termfind`]).
    pub(crate) find: Option<crate::termfind::TermFind>,
    /// Copy mode (vi keys, a caret, `y`), while on ([`crate::copymode`]).
    pub(crate) copy: Option<crate::copymode::CopyMode>,
    /// Claude Code's own record of the session the foreground `claude` is
    /// in, when `resume.claude_files` is on and no report came
    /// ([`crate::claudesessionfile`]); refreshed ~1×/s by `poll_panes`.
    pub(crate) claude_file: Option<crate::claudesessionfile::FileResume>,
}

impl TermPane {
    /// A pane on `pty`, writing to it, with nothing tracked yet.
    pub(crate) fn new(pty: PtyTerm) -> Self {
        let input = pty.writer();
        TermPane {
            pty,
            input,
            cmd: None,
            cmd_since: None,
            tail: Default::default(),
            read_at: 0,
            spans: Default::default(),
            trail: Default::default(),
            find: None,
            copy: None,
            claude_file: None,
            images: Default::default(),
        }
    }
}
