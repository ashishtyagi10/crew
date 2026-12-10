//! The turn's lane: which phase held the turn WHEN, in order, for the turn
//! bar under the code line (`chatturnbar`).
//!
//! `chatstrip` keeps how long each phase held, summed, which is what a
//! receipt wants once the turn is over. A bar drawn while the turn runs wants
//! the order too: think, then read, then think, then run, each where it fell,
//! so the bar reads as the turn's own timeline growing to the right. The same
//! events feed both (`chatphase::of_event`), so the two never disagree on
//! what a phase was.
//!
//! The lane is drawn on a time axis whose span steps up as the turn runs
//! ([`span_ms`]): 15 s, then 30 s, a minute… The head stops short of the end,
//! so a full bar never appears before the turn is done, and when it steps up
//! the whole timeline sweeps left to make room ([`Lane::span`], swept on the
//! readout clock). It shows elapsed time, not a guessed percent, so it never
//! has to be wrong about how long the turn will take.
use crew_plugin::PluginEvent;

use crate::chatstrip::Kind;
use crate::readout::Counter;

/// The axis spans, in seconds. Past the last one, whole hours.
const SPANS: [u64; 9] = [15, 30, 60, 120, 300, 600, 1_200, 1_800, 3_600];
/// How far along its span the head may run before the span steps up.
pub(crate) const HEADROOM: f64 = 0.85;
/// Runs kept. A long turn that changes phase more often merges its shortest
/// runs into the ones before them, which keeps the drawing bounded; a run
/// that short is under a pixel at any span that needs the merge.
const MAX_RUNS: usize = 48;

/// One turn's lane, reset when the turn starts (`chatwatch::track_turn`).
#[derive(Debug, Default)]
pub(crate) struct Lane {
    began: u64,
    /// Each phase and when it took over, in order. Empty until a turn starts.
    runs: Vec<(Kind, u64)>,
    /// The axis span the bar is showing, swept when it steps up.
    pub(crate) span: Counter,
    /// The plan's done fraction the stepper is showing, swept on each step.
    pub(crate) fill: Counter,
}

impl Lane {
    /// A turn that began at `now`: the model thinks first.
    pub(crate) fn start(now: u64) -> Self {
        Self {
            began: now,
            runs: vec![(Kind::Think, now)],
            ..Self::default()
        }
    }

    /// Fold in an event heard at `now`: a new phase starts a new run.
    pub(crate) fn hear(&mut self, ev: &PluginEvent, now: u64) {
        let Some(p) = crate::chatphase::of_event(ev) else {
            return;
        };
        let k = Kind::of(p);
        match self.runs.last() {
            Some((last, _)) if *last != k => self.runs.push((k, now.max(self.began))),
            _ => return,
        }
        if self.runs.len() > MAX_RUNS {
            self.merge_shortest(now);
        }
    }

    /// Fold the shortest run (never the first or the open one) into the run
    /// before it.
    fn merge_shortest(&mut self, now: u64) {
        let end = |i: usize| self.runs.get(i + 1).map_or(now, |r| r.1);
        let n = self.runs.len();
        if let Some(i) = (1..n - 1).min_by_key(|&i| end(i).saturating_sub(self.runs[i].1)) {
            self.runs.remove(i);
        }
        // Two neighbours of one kind are one run.
        self.runs.dedup_by(|b, a| a.0 == b.0);
    }

    /// The phase holding the turn now.
    pub(crate) fn current(&self) -> Option<Kind> {
        self.runs.last().map(|r| r.0)
    }

    /// The runs as `(kind, from, to)` in ms since the turn began, the last
    /// one open up to `now`.
    pub(crate) fn runs_at(&self, now: u64) -> Vec<(Kind, u64, u64)> {
        let n = self.runs.len();
        (0..n)
            .map(|i| {
                let (k, from) = self.runs[i];
                let to = self.runs.get(i + 1).map_or(now, |r| r.1).max(from);
                (k, from - self.began, to.saturating_sub(self.began))
            })
            .collect()
    }
}

/// The axis span for a turn `elapsed` ms old: the first span the head sits
/// within [`HEADROOM`] of. Never less than the first, and past the table
/// whole hours.
pub(crate) fn span_ms(elapsed: u64) -> u64 {
    let fits = |s: u64| elapsed as f64 <= HEADROOM * (s * 1000) as f64;
    match SPANS.into_iter().find(|&s| fits(s)) {
        Some(s) => s * 1000,
        None => (1..)
            .map(|h| h * 3_600_000)
            .find(|&s| fits(s / 1000))
            .unwrap_or(u64::MAX),
    }
}

#[cfg(test)]
#[path = "chatlane_tests.rs"]
mod tests;
