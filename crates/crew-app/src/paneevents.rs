//! What happens to panes, as a stream `crew pane events` follows
//! (docs/plan/pane-control.md, D5 and step 6).
//!
//! One ring for the whole app, held by [`crate::canvas`], so a script has one
//! cursor across every window. The CLI polls `PaneEvents{after}`; each answer
//! is immediate, so no connection is held open. `dropped` says how many
//! events fell off the front before the client asked for them.
use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

pub use crate::paneeventkind::Kind;

/// Events kept: a client that polls every 250 ms falls behind only in a storm.
pub(crate) const CAP: usize = 1024;

/// The most a text field carries, in bytes.
const TEXT_CAP: usize = 2048;

/// One event, as one JSON line: `{"seq":3,"ms":…,"pane":"pane:7","type":"bell"}`.
#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
pub struct PaneEvent {
    /// Counts from 1 for the life of the app; a client polls from the last it saw.
    pub seq: u64,
    /// Unix time in milliseconds.
    pub ms: u64,
    /// The pane, `pane:N`.
    pub pane: String,
    #[serde(flatten)]
    pub kind: Kind,
}

/// `s` with control characters removed and cut to [`TEXT_CAP`] bytes on a
/// character boundary, so a title cannot drive the reader's terminal.
pub(crate) fn clean(s: &str) -> String {
    let mut out = String::with_capacity(s.len().min(TEXT_CAP));
    for c in s.chars().filter(|c| !c.is_control()) {
        if out.len() + c.len_utf8() > TEXT_CAP {
            break;
        }
        out.push(c);
    }
    out
}

/// The app's events, oldest first.
#[derive(Default)]
pub(crate) struct Ring {
    buf: VecDeque<PaneEvent>,
    /// The last seq handed out.
    seq: u64,
}

/// One answer to a poll: the events after the cursor, the cursor to poll
/// from next, and how many events the client missed.
#[derive(Debug, PartialEq)]
pub(crate) struct Slice {
    pub events: Vec<PaneEvent>,
    pub next: u64,
    pub dropped: u64,
}

impl Ring {
    pub(crate) fn push(&mut self, uid: u32, ms: u64, kind: Kind) {
        self.seq += 1;
        self.buf.push_back(PaneEvent {
            seq: self.seq,
            ms,
            pane: crate::paneaddr::format(uid),
            kind,
        });
        while self.buf.len() > CAP {
            self.buf.pop_front();
        }
    }

    /// The events after `after` (`None`: from now on, nothing yet), for pane
    /// `pane` only when one is named, focus moves only with `all`.
    ///
    /// A cursor past the newest event is from before a `/restart`: every
    /// event this app has kept is new to that client.
    pub(crate) fn since(&self, after: Option<u64>, pane: Option<&str>, all: bool) -> Slice {
        let after = match after {
            None => self.seq,
            Some(a) if a > self.seq => 0,
            Some(a) => a,
        };
        let oldest = self.buf.front().map_or(self.seq + 1, |e| e.seq);
        let events = self
            .buf
            .iter()
            .filter(|e| e.seq > after)
            .filter(|e| pane.is_none_or(|p| e.pane == p))
            .filter(|e| all || e.kind.by_default())
            .cloned()
            .collect();
        Slice {
            events,
            next: self.seq,
            dropped: oldest.saturating_sub(after + 1),
        }
    }
}

/// The shell said a command ended (OSC 133 `D`). One the poll gave a span is
/// reported from the span ([`crate::panewatch`]); one too fast for a span is
/// reported here, or a script waiting for it would wait forever.
pub(crate) fn done_mark(
    t: &mut crate::pane::TermPane,
    code: Option<i32>,
    ms: u64,
    uid: u32,
    notes: &mut Vec<(u32, Kind)>,
) {
    let at = t.span_end();
    if !t.spans.finished(code, at, ms) {
        notes.push((uid, Kind::CommandFinished { cmd: None, code }));
    }
}

/// Bell and notification drains from the read tick (`poll.rs`), queued on
/// the canvas until [`crate::canvas`] moves them into the ring. Capped, so a
/// canvas nobody drains cannot grow without end.
pub(crate) fn note_drained(
    notes: &mut Vec<(u32, Kind)>,
    uid: u32,
    rang: bool,
    asked: Option<&(String, String, bool)>,
) {
    if rang {
        notes.push((uid, Kind::Bell));
    }
    if let Some((title, body, _)) = asked {
        let (title, body) = (clean(title), clean(body));
        notes.push((uid, Kind::Notify { title, body }));
    }
    if notes.len() > CAP {
        notes.drain(..notes.len() - CAP);
    }
}

#[cfg(test)]
#[path = "paneevents_tests.rs"]
mod tests;
