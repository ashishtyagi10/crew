//! Turns what panes look like now into [`crate::paneevents`]: one memo of
//! every pane in every window, compared each tick. Comparing rather than
//! hooking every spawn and close path means no path can forget to report,
//! and a pane moving to another window reads as neither closed nor opened.
use std::collections::HashMap;

use crate::pane::Pane;
use crate::paneevents::{clean, Kind};
use crate::panestate::EntryState;

/// What one window shows the watcher.
pub(crate) struct View<'a> {
    pub panes: &'a mut [Pane],
    /// The focused pane, when this is the window last used.
    pub focused: Option<usize>,
    pub runs: &'a crate::panewait::Runs,
}

/// One pane as last seen.
pub(crate) struct Seen {
    label: Option<String>,
    kind: &'static str,
    title: String,
    dir: Option<String>,
    state: EntryState,
    /// `at_ms` of the newest command span announced as started / finished.
    pub(crate) span_started: u64,
    pub(crate) span_done: u64,
    /// Its `crew pane run` command's end was announced.
    run_done: bool,
}

#[derive(Default)]
pub(crate) struct Watch {
    seen: HashMap<u32, Seen>,
    focus: Option<u32>,
}

impl Watch {
    /// Compare every window's panes with the memo, at monotonic `mono` (the
    /// clock the nav's state uses), and say what changed, in order.
    pub(crate) fn observe(&mut self, windows: &mut [View], mono: u64) -> Vec<(u32, Kind)> {
        let mut out = Vec::new();
        let mut alive = Vec::new();
        let mut focus = None;
        for w in windows.iter_mut() {
            for (i, p) in w.panes.iter_mut().enumerate() {
                alive.push(p.uid);
                if w.focused == Some(i) {
                    focus = Some(p.uid);
                }
                self.one(p, mono, &mut out);
            }
        }
        let mut gone: Vec<u32> = self
            .seen
            .keys()
            .filter(|u| !alive.contains(u))
            .copied()
            .collect();
        // Oldest first, as they were opened, not in the map's order.
        gone.sort_unstable();
        for uid in gone {
            let Some(s) = self.seen.remove(&uid) else {
                continue;
            };
            let kept = windows.iter().find_map(|w| w.runs.get(uid));
            if let (Some(code), false) = (kept, s.run_done) {
                out.push((uid, Kind::RunFinished { code }));
            }
            let (label, kind) = (s.label, s.kind.to_string());
            out.push((uid, Kind::PaneClosed { label, kind }));
        }
        if focus.is_some() && focus != self.focus {
            self.focus = focus;
            out.extend(focus.map(|u| (u, Kind::FocusChanged)));
        }
        out
    }

    /// One pane: new, or what moved since last time.
    fn one(&mut self, p: &mut Pane, mono: u64, out: &mut Vec<(u32, Kind)>) {
        let uid = p.uid;
        let state = crate::panestate::state_of(p, mono);
        let title = clean(&p.title_text());
        let dir = p.dir.as_ref().map(|d| clean(&d.to_string_lossy()));
        let label = p
            .name
            .clone()
            .or_else(|| p.label.clone())
            .map(|l| clean(&l));
        // Commands already run are history, not news; a run that already
        // ended is news, and is reported below.
        let s = self.seen.entry(uid).or_insert_with(|| {
            let newest = crate::panewatchcmd::spans(p)
                .and_then(|s| s.0.last())
                .map_or(0, |s| s.at_ms);
            let kind = crate::panes_roster::kind_of(p);
            let opened = Kind::PaneOpened {
                label: label.clone(),
                kind: kind.into(),
            };
            out.push((uid, opened));
            Seen {
                label: label.clone(),
                kind,
                title: title.clone(),
                dir: dir.clone(),
                state,
                span_started: newest,
                span_done: newest,
                run_done: false,
            }
        });
        s.label = label;
        if s.title != title {
            out.push((
                uid,
                Kind::TitleChanged {
                    title: title.clone(),
                },
            ));
            s.title = title;
        }
        if s.dir != dir {
            if let Some(cwd) = dir.clone() {
                out.push((uid, Kind::CwdChanged { cwd }));
            }
            s.dir = dir;
        }
        crate::panewatchcmd::commands(p, s, mono, out);
        if !s.run_done {
            if let Some(code) = crate::panewatchcmd::run_ended(p) {
                out.push((uid, Kind::RunFinished { code }));
                s.run_done = true;
            }
        }
        if s.state != state {
            let (from, to) = (word(s.state), word(state));
            out.push((uid, Kind::StateChanged { from, to }));
            s.state = state;
        }
    }
}

/// A state's stable name on the wire, not the nav's word for it (`you`).
pub(crate) fn word(s: EntryState) -> String {
    let w = match s {
        EntryState::Waiting => "waiting",
        EntryState::Working => "working",
        EntryState::Failed => "failed",
        EntryState::Done => "done",
        EntryState::Exited => "exited",
        EntryState::Idle => "idle",
    };
    w.to_string()
}

#[cfg(test)]
#[path = "panewatch_tests.rs"]
pub(crate) mod tests;
