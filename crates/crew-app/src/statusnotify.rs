//! What a terminal pane's program status changes (OSC 7501) tell the rest
//! of crew: a `status_changed` / `status_removed` event for every change,
//! and a toast when a program says it is `done` or hit an `error`.
//!
//! `blocked` raises no toast here: [`crate::blocked::pane_blocked`] reads
//! the record, so the once-a-second blocked check badges, notifies and
//! auto-focuses it exactly as it does a question read off the screen.
//!
//! Toasts are limited to one per pane per [`GAP_MS`] (the spec only says
//! SHOULD rate-limit; 5 s is crew's choice). The foreground command ending
//! (`crate::notify::agent_done`) shares the limit, so a program that says
//! `done` and then exits is one toast, not two. The run wrappers' own
//! reports (`crew.run`) raise none: that end is `agent_done`'s to tell.
use std::collections::HashMap;

use crate::notify::NotifyKind;
use crate::pane::TermPane;
use crate::paneevents::{clean, Kind};
use crate::panerecord::{kind_word, shown, state_word};
use crew_term::ProgState;

/// The least time between two toasts from one pane.
pub(crate) const GAP_MS: u64 = 5_000;

/// When each pane last raised a toast.
#[derive(Default)]
pub(crate) struct Toasts {
    last: HashMap<u32, u64>,
}

impl Toasts {
    /// Whether pane `uid` may raise a toast at `now`; if so, that is noted.
    pub(crate) fn allow(&mut self, uid: u32, now: u64) -> bool {
        if self
            .last
            .get(&uid)
            .is_some_and(|&t| now.saturating_sub(t) < GAP_MS)
        {
            return false;
        }
        // Only the panes inside the window matter; the rest would only grow.
        self.last.retain(|_, t| now.saturating_sub(*t) < GAP_MS);
        self.last.insert(uid, now);
        true
    }
}

/// Raise `toast` for `p`: its attention marker when you are `elsewhere`,
/// and the notification unless the pane raised one in the last [`GAP_MS`].
pub(crate) fn raise(
    p: &mut crate::pane::Pane,
    toast: Option<(NotifyKind, String)>,
    elsewhere: bool,
    (toasts, out): (&mut Toasts, &mut Vec<(NotifyKind, String, String)>),
) {
    let Some((kind, what)) = toast else {
        return;
    };
    let ms = crate::anim::now_ms();
    if elsewhere {
        crate::attention::raise(p, kind, ms);
    }
    if toasts.allow(p.uid, ms) {
        out.push((kind, p.title_text(), what));
    }
}

/// Every status change pane `uid`'s programs made since the last read: the
/// events are queued in `notes`; the toast owed, if any, is returned (the
/// newest `done`/`error` the pane moved into, and the app that said it).
pub(crate) fn drain(
    t: &mut TermPane,
    uid: u32,
    notes: &mut Vec<(u32, Kind)>,
) -> Option<(NotifyKind, String)> {
    let mut toast = None;
    for c in t.pty.take_status_changes() {
        let Some(r) = c.record else {
            notes.push((uid, Kind::StatusRemoved { id: clean(&c.id) }));
            continue;
        };
        let kind = match (r.state, c.before == Some(r.state)) {
            (_, true) => None, // only its words moved
            // Crew's own wrapper: `agent_done` already says the command ended.
            _ if c.id == crate::panerun::RUN_ID => None,
            (ProgState::Done, _) => Some(NotifyKind::AgentDone),
            (ProgState::Error, _) => Some(NotifyKind::Failed),
            _ => None,
        };
        // The toast reads "✓ {what} finished in {pane}": the app, not its msg.
        if let Some(kind) = kind {
            let what = r.app.as_deref().map(shown);
            toast = Some((kind, what.unwrap_or_else(|| "a program".into())));
        }
        let words = r.msg.as_deref().map(shown).filter(|m| !m.is_empty());
        notes.push((
            uid,
            Kind::StatusChanged {
                id: clean(&c.id),
                state: state_word(r.state).into(),
                kind: r.kind.map(|k| kind_word(k).into()),
                app: r.app.as_deref().map(clean),
                msg: words.as_deref().map(clean),
            },
        ));
    }
    if notes.len() > crate::paneevents::CAP {
        notes.drain(..notes.len() - crate::paneevents::CAP);
    }
    toast
}

#[cfg(test)]
#[path = "statusnotify_tests.rs"]
mod tests;
