//! Pane autopilot: answers a pane's agent while you are away
//! (`docs/plan/pane-autopilot.md`).
//!
//! `/autopilot <goal>` turns it on for a terminal pane. While you are away
//! (no key or click for [`AWAY_AFTER_MS`], or the window not focused) and that
//! pane is blocked on a question, crew reads what is asked
//! ([`crate::autopilotask`]), refuses anything outside the safe set
//! ([`crate::autopilotsafe`]), asks the decider, and answers through the same
//! path `crew pane keys` / `send` use. This file holds the per-pane state and
//! the rules every answer passes; the tick is `autopilottick.rs`.
use std::collections::VecDeque;
use std::hash::{Hash, Hasher};
use std::sync::mpsc::Receiver;

/// Away this long (no key, click or scroll into crew) before autopilot acts.
pub(crate) const AWAY_AFTER_MS: u64 = 2 * 60 * 1000;
/// Answers per pane per hour; past it, autopilot pauses and hands off.
pub(crate) const MAX_PER_HOUR: usize = 30;
/// Decisions started per pane per hour (a jittery screen drops and restarts
/// them, and each is a model call); past it, autopilot pauses.
pub(crate) const MAX_STARTED_PER_HOUR: usize = 60;
/// The same question answered this many times in a row within one turn is
/// a loop: hand off.
pub(crate) const MAX_REPEATS: u32 = 5;
const HOUR_MS: u64 = 60 * 60 * 1000;

pub(crate) use crate::autopilotprompt::{Context, Decider};
pub(crate) use crate::autopilots::Autopilots;

/// A decision in flight: what the screen and the person's last input were
/// when it started, so a stale answer is thrown away, not typed.
pub(crate) struct Pending {
    pub(crate) hash: u64,
    pub(crate) input_ms: u64,
    pub(crate) moment: crate::autopilotturn::Moment,
    /// What the question read as when the decision started.
    pub(crate) ask: Option<crate::autopilotask::Ask>,
    pub(crate) rx: Receiver<String>,
}

/// One pane's autopilot.
pub(crate) struct Autopilot {
    pub(crate) goal: String,
    /// When each answer of the last hour went in.
    answered: VecDeque<u64>,
    /// When each decision of the last hour was started.
    started: VecDeque<u64>,
    /// The screen's hash and since when it has held still.
    still: (u64, u64),
    /// The question last answered, and how many times in a row.
    last: Option<(u64, u32)>,
    /// The screen just answered, until it changes: the agent has not redrawn
    /// yet, and answering it again would press the key twice.
    pub(crate) settling: Option<u64>,
    /// The question last handed to the person: not asked about again.
    pub(crate) handed: Option<u64>,
    pub(crate) pending: Option<Pending>,
    /// The agent has worked since autopilot's last instruction, so an idle
    /// prompt now is the end of a turn. True at the start: turning autopilot
    /// on beside an idle agent and walking away means "carry on".
    pub(crate) worked: bool,
    /// The screen the last instruction was typed on.
    sent: Option<u64>,
    /// Why it stopped answering until turned on again, if it did.
    pub(crate) paused: Option<String>,
    /// What the pane asks now, in a few words, for the journal.
    pub(crate) asking: String,
    pub(crate) log: crate::autopilotlog::Journal,
}

impl Autopilot {
    pub(crate) fn new(goal: &str) -> Self {
        Self {
            goal: goal.trim().to_string(),
            answered: VecDeque::new(),
            started: VecDeque::new(),
            still: (0, 0),
            last: None,
            settling: None,
            handed: None,
            pending: None,
            worked: true,
            sent: None,
            paused: None,
            asking: String::new(),
            log: Default::default(),
        }
    }

    /// Why the question at `hash` must go to the person before any decider
    /// is asked: the hourly cap, or the same question again and again.
    pub(crate) fn limit(&mut self, hash: u64, now: u64) -> Option<String> {
        self.answered.retain(|t| now.saturating_sub(*t) < HOUR_MS);
        self.started.retain(|t| now.saturating_sub(*t) < HOUR_MS);
        if self.answered.len() >= MAX_PER_HOUR || self.started.len() >= MAX_STARTED_PER_HOUR {
            let why = format!("its hourly limit ({MAX_PER_HOUR} answers, {MAX_STARTED_PER_HOUR} decisions); autopilot paused");
            self.paused = Some(why.clone());
            return Some(why);
        }
        match self.last {
            Some((h, n)) if h == hash && n >= MAX_REPEATS => {
                Some(format!("the same question {n} times in a row"))
            }
            _ => None,
        }
    }

    /// Note an answer to the question at `hash`.
    pub(crate) fn answered(&mut self, hash: u64, now: u64, line: String) {
        self.answered.push_back(now);
        self.settling = Some(hash);
        self.last = match self.last {
            Some((h, n)) if h == hash => Some((h, n + 1)),
            _ => Some((hash, 1)),
        };
        self.log.answers += 1;
        self.note(line);
    }

    /// Whether the screen at `hash` is still the one just answered. A
    /// different screen ends the wait, so the same dialog drawn again later
    /// is a real second ask (and counts toward [`MAX_REPEATS`]).
    pub(crate) fn settling(&mut self, hash: u64) -> bool {
        if self.settling.is_some_and(|h| h != hash) {
            self.settling = None;
        }
        self.settling.is_some()
    }

    /// Note a decision started.
    pub(crate) fn started(&mut self, now: u64) {
        self.started.push_back(now);
    }

    /// Fold in this look at the screen: how long (ms) it has held still, and
    /// a hand-off forgotten once its screen is gone, so the same question
    /// asked again later is decided afresh.
    pub(crate) fn observe(&mut self, hash: u64, now: u64) -> u64 {
        if self.still.0 != hash {
            self.still = (hash, now);
        }
        if self.handed.is_some_and(|h| h != hash) {
            self.handed = None;
        }
        now.saturating_sub(self.still.1)
    }

    /// Whether the agent has worked since the last instruction. A turn may
    /// start and end between two 1 Hz looks, never seen working: a screen
    /// that changed since and has settled again is such a turn.
    pub(crate) fn saw(&mut self, working: bool, hash: u64, quiet_ms: u64) {
        let answered = self.sent.is_some_and(|h| h != hash);
        self.worked |= working || (answered && quiet_ms >= crate::autopilotturn::TURN_QUIET_MS);
    }

    /// An instruction went in: the agent must work before the next, and a
    /// question it repeats from here on is counted afresh.
    pub(crate) fn new_turn(&mut self, hash: u64) {
        self.worked = false;
        self.sent = Some(hash);
        self.last = None;
    }

    pub(crate) fn note(&mut self, line: String) {
        self.log.note(&self.asking, line);
    }

    pub(crate) fn answers_this_hour(&self) -> usize {
        self.answered.len()
    }
}

/// Whether the person is away: hands off crew for `AWAY_AFTER_MS`, or the
/// window is not focused. `win_focus` `None` (not yet told) is not away.
pub(crate) fn away(now: u64, last_input_ms: u64, win_focus: Option<bool>) -> bool {
    win_focus == Some(false) || now.saturating_sub(last_input_ms) >= AWAY_AFTER_MS
}

/// The screen's identity for "is this still the same question": the rendered
/// tail `blocked` watches, so a blink above a dialog does not change it.
pub(crate) fn screen_hash(rows: &[String]) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    crate::blocked::tail(rows, crate::blocked::STABLE_ROWS).hash(&mut h);
    h.finish()
}

#[cfg(test)]
#[path = "autopilot_tests.rs"]
mod tests;
