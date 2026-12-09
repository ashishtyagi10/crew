//! How a `crew pane run` pane says its command ended (docs/plan/pane-control.md,
//! D4). The wrapper prints `OSC 133 ; D ; <code> ; aid=<nonce>` after the
//! command, with a nonce only crew and the wrapper know. Only a `D` carrying
//! that nonce counts: a program printing a fake `D;0`, or a shell's own
//! integration reporting each command it runs, is somebody else's `D`.
//!
//! For a pane spawned without the wrapper (`--shell none`, and Windows), the
//! code is the child's own exit status instead.

/// Where a run pane's code comes from, and the code once known.
#[derive(Default, Debug)]
pub(crate) struct RunWatch {
    how: How,
    /// `Some` once the run ended: the code, or `None` when it ended without one.
    pub(crate) code: Option<Option<i32>>,
    /// The child was reaped for its status: its pid may now be another
    /// process's, so nothing may signal it.
    pub(crate) reaped: bool,
}

#[derive(Default, Debug)]
enum How {
    /// Not a run pane.
    #[default]
    Not,
    /// The wrapper's report tagged with this nonce.
    Tagged(String),
    /// The child's exit status.
    Child,
}

/// A run pane's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunState {
    Running,
    /// The run ended: its code, or `None` when it ended without reporting one
    /// (the wrapper was killed, or the pane closed first).
    Ended(Option<i32>),
}

impl RunWatch {
    /// Watch for the wrapper's report tagged `aid`.
    pub(crate) fn tagged(&mut self, aid: String) {
        *self = Self {
            how: How::Tagged(aid),
            ..Self::default()
        };
    }

    /// Take the code from the child's exit status.
    pub(crate) fn child(&mut self) {
        *self = Self {
            how: How::Child,
            ..Self::default()
        };
    }

    pub(crate) fn is_child(&self) -> bool {
        matches!(self.how, How::Child)
    }

    pub(crate) fn is_run(&self) -> bool {
        !matches!(self.how, How::Not)
    }

    /// `rest` is an OSC 133 payload. True when it is this run's own report,
    /// which nothing else should see: it is crew talking to itself, not a
    /// command the shell ran. The first report is kept; a later one (the
    /// user's shell inherits nothing that would send it, but a program could
    /// echo the bytes back) changes nothing.
    pub(crate) fn see(&mut self, rest: &str) -> bool {
        let How::Tagged(aid) = &self.how else {
            return false;
        };
        let mut parts = rest.split(';');
        if parts.next().map(str::trim) != Some("D") {
            return false;
        }
        let params: Vec<&str> = parts.collect();
        let ours = params
            .iter()
            .any(|p| p.trim().strip_prefix("aid=") == Some(aid.as_str()));
        if !ours {
            return false;
        }
        if self.code.is_none() {
            self.code = Some(params.first().and_then(|c| c.trim().parse().ok()));
        }
        true
    }
}

#[cfg(test)]
#[path = "runmark_tests.rs"]
mod tests;
