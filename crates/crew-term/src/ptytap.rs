//! Copies of a pane's raw output, for the two readers that need more than
//! its grid (child module of `pty`). Both are off until asked for, and cost
//! nothing then.
use super::*;
use crate::{Snapshot, Tail};

#[derive(Default)]
pub(super) struct Tap {
    /// Inter-pane `ask`: `Some(buf)` while an ask targets this pane, so the
    /// asker's liveness engine can scan the output (lossy UTF-8) for its
    /// answer sentinel. See crew-app `askwait`.
    ask: Option<String>,
    /// The pane server: every byte for its clients (see `ptyhost`).
    host: Option<Hosted>,
}

#[derive(Default)]
struct Hosted {
    out: Vec<u8>,
    tail: Tail,
}

impl Tap {
    pub(super) fn feed(&mut self, chunk: &[u8]) {
        if let Some(buf) = &mut self.ask {
            buf.push_str(&String::from_utf8_lossy(chunk));
        }
        if let Some(h) = &mut self.host {
            h.out.extend_from_slice(chunk);
            h.tail.feed(chunk);
        }
    }
}

impl PtyTerm {
    /// Begin taking a copy of this pane's raw output for an inter-pane `ask`
    /// (see `take_capture`). Idempotent; keeps any already-captured bytes.
    pub fn start_capture(&mut self) {
        self.tap.ask.get_or_insert_with(String::new);
    }

    /// Stop copying output (the ask resolved). Discards the buffer.
    pub fn stop_capture(&mut self) {
        self.tap.ask = None;
    }

    /// Drain the output captured since the last call (empty when not
    /// capturing), leaving capture on so the next tick's delta accrues.
    pub fn take_capture(&mut self) -> String {
        self.tap
            .ask
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    /// Keep the raw output for the pane server from here on. Called before
    /// the first read, or the tail would start mid-sequence.
    pub(crate) fn keep_output(&mut self) {
        self.tap.host.get_or_insert_with(Hosted::default);
    }

    /// The bytes fed to the core since the last call, exactly.
    pub(crate) fn take_output(&mut self) -> Vec<u8> {
        self.tap
            .host
            .as_mut()
            .map(|h| std::mem::take(&mut h.out))
            .unwrap_or_default()
    }

    /// This pane as bytes for a fresh core of its size, holding everything
    /// fed so far, an unfinished sequence included.
    pub(crate) fn snapshot(&mut self, cap: usize) -> Snapshot {
        let tail = self.tap.host.as_ref().map_or(&[][..], |h| h.tail.bytes());
        self.core.snapshot(cap, tail)
    }

    /// How much of an unfinished sequence is held.
    #[cfg(all(test, unix))]
    pub(crate) fn tail_len(&self) -> usize {
        self.tap.host.as_ref().map_or(0, |h| h.tail.bytes().len())
    }
}
