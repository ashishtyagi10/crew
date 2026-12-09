//! `crew pane wait`: how a run stands (docs/plan/pane-control.md, D4, D5).
//! The CLI polls; each answer is immediate, so no connection is held open.
//!
//! A run pane can close the moment its command ends (`--close`, or a direct
//! run), in the same tick its code arrives, so the code is kept when the
//! pane closes and `wait` still answers after the pane is gone.
use std::collections::VecDeque;

use crew_term::RunState;

use crate::app::CrewApp;
use crate::ipc_types::Reply;
use crate::pane::PaneContent;

/// Closed runs kept: enough for any script, bounded for a long-lived app.
const KEEP: usize = 256;

/// The codes of run panes that closed, oldest first: `(uid, code)`, where a
/// `None` code is a run that ended without reporting one.
#[derive(Default)]
pub(crate) struct Runs(VecDeque<(u32, Option<i32>)>);

impl Runs {
    pub(crate) fn keep(&mut self, uid: u32, code: Option<i32>) {
        self.0.push_back((uid, code));
        while self.0.len() > KEEP {
            self.0.pop_front();
        }
    }

    /// The code of closed run `uid`, if it was one.
    pub(crate) fn get(&self, uid: u32) -> Option<Option<i32>> {
        self.0
            .iter()
            .rev()
            .find(|(u, _)| *u == uid)
            .map(|(_, c)| *c)
    }
}

impl CrewApp {
    /// Pane `idx` is about to close: if it is a run, keep its code. A run
    /// still going when its pane closes ended without one.
    pub(crate) fn keep_run(&mut self, idx: usize) {
        let Some(p) = self.panes.get_mut(idx) else {
            return;
        };
        let PaneContent::Terminal(t) = &mut p.content else {
            return;
        };
        match t.pty.run_state() {
            Some(RunState::Ended(code)) => self.runs.keep(p.uid, code),
            Some(RunState::Running) => self.runs.keep(p.uid, None),
            None => {}
        }
    }

    /// How the run in pane `i` stands.
    pub(crate) fn pane_wait(&mut self, i: usize) -> Reply {
        let Some(p) = self.panes.get_mut(i) else {
            return Reply::Failed {
                message: "the pane closed".into(),
            };
        };
        let pane = crate::paneaddr::format(p.uid);
        let state = match &mut p.content {
            PaneContent::Terminal(t) => t.pty.run_state(),
            _ => None,
        };
        match state {
            Some(RunState::Running) => Reply::Running { pane },
            Some(RunState::Ended(code)) => Reply::Ended { pane, code },
            None => Reply::Failed {
                message: format!("{pane} was not opened by `crew pane run`"),
            },
        }
    }
}
