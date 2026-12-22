//! Autopilot's 1 Hz pass, run from `tick_blocked` after the panes' tails are
//! observed: start a decision for a blocked pane while you are away, and act
//! on one that has come back, if nothing moved in the meantime.
use std::sync::mpsc::TryRecvError;

use crate::app::CrewApp;
use crate::autopilot::{self, Context, Pending};
use crate::autopilotask::Ask;
use crate::autopilotgrammar::Decision;
use crate::autopilotturn::Moment;
use crate::pane::PaneContent;
use crew_term::TermModel;

/// Rows of screen the decider is shown, counted up from the bottom.
const SCREEN_ROWS: usize = 60;

/// One look at a pane: its screen, and what autopilot reads off it.
struct Seen {
    moment: Option<Moment>,
    /// What a question asks; `None` at the end of a turn, or no moment.
    ask: Option<Ask>,
    cols: u16,
    dir: Option<std::path::PathBuf>,
    rows: Vec<String>,
    hash: u64,
    away: bool,
    draft: bool,
}

impl Seen {
    fn read(&self) -> Option<Ask> {
        (self.moment == Some(Moment::Question))
            .then(|| crate::autopilotask::of(&self.rows, self.cols))
    }
}

impl CrewApp {
    /// One pass over every pane with autopilot on. Returns whether anything
    /// changed (a repaint is due).
    pub(crate) fn tick_autopilot(&mut self, now: u64) -> bool {
        let away = autopilot::away(now, self.last_input_ms, self.win_focus);
        self.autopilot_back(away);
        if self.autopilot.panes.is_empty() {
            return self.autopilot_badges();
        }
        let uids: Vec<u32> = self.autopilot.panes.keys().copied().collect();
        let mut changed = false;
        for uid in uids {
            match self.panes.iter().position(|p| p.uid == uid) {
                Some(i) => changed |= self.autopilot_pane(i, uid, now, away),
                // The pane closed: its autopilot goes with it.
                None => drop(self.autopilot.panes.remove(&uid)),
            }
        }
        changed | self.autopilot_badges()
    }

    fn autopilot_pane(&mut self, i: usize, uid: u32, now: u64, away: bool) -> bool {
        let p = &self.panes[i];
        let PaneContent::Terminal(t) = &p.content else {
            return false;
        };
        let rows = crate::search::rows_text(&t.pty.cells(false), p.grid.cols, p.grid.rows, false);
        let hash = autopilot::screen_hash(&rows);
        let working = crate::autopilotturn::working(p, now);
        let Some(ap) = self.autopilot.panes.get_mut(&uid) else {
            return false;
        };
        let quiet = ap.observe(hash, now);
        ap.saw(working, hash, quiet);
        let seen = Seen {
            moment: crate::autopilotturn::moment(&self.panes[i], now, ap.worked, quiet),
            ask: None,
            cols: self.panes[i].grid.cols,
            draft: crate::autopilotturn::draft(&self.panes[i], &rows),
            dir: self.panes[i].dir.clone(),
            rows,
            hash,
            away,
        };
        let seen = Seen {
            ask: seen.read(),
            ..seen
        };
        ap.asking = crate::autopilotlog::asked(seen.moment, seen.ask.as_ref());
        match ap.pending.is_some() {
            true => self.autopilot_drain(i, uid, seen, now),
            false => self.autopilot_start(i, uid, seen, now),
        }
    }

    /// Act on a decision that has come back, if nothing moved meanwhile.
    fn autopilot_drain(&mut self, i: usize, uid: u32, seen: Seen, now: u64) -> bool {
        let input_ms = self.last_input_ms;
        let Some(ap) = self.autopilot.panes.get_mut(&uid) else {
            return false;
        };
        let Some(pending) = &ap.pending else {
            return false;
        };
        let reply = match pending.rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => "HUMAN the decider failed".into(),
        };
        let pending = ap.pending.take().expect("checked above");
        // You came back, or the screen moved on, or it now reads as asking
        // something else: the answer was for a question no longer there.
        if !seen.away
            || seen.moment != Some(pending.moment)
            || pending.hash != seen.hash
            || pending.input_ms != input_ms
            || seen.ask != pending.ask
        {
            ap.note("dropped an answer: the screen moved or you came back".into());
            return false;
        }
        let d = crate::autopilotgrammar::parse(&reply);
        // The checks again, on the screen as it is now, then what the answer
        // would choose on it.
        let checked = match &seen.ask {
            Some(ask) => crate::autopilotsafe::check(ask, seen.dir.as_deref()),
            None => crate::autopilotturn::check(&seen.rows, seen.cols, seen.draft),
        };
        if let Err(why) =
            checked.and_then(|()| crate::autopilotmenu::vet(&seen.rows, seen.ask.as_ref(), &d))
        {
            return self.autopilot_handoff(i, uid, seen.hash, why);
        }
        if pending.moment == Moment::TurnEnded && matches!(d, Decision::Say(_)) {
            ap.new_turn(seen.hash);
        }
        self.autopilot_act(i, uid, seen.hash, d, now)
    }

    /// Start a decision for a pane waiting on someone, while you are away.
    fn autopilot_start(&mut self, i: usize, uid: u32, seen: Seen, now: u64) -> bool {
        let Some(ap) = self.autopilot.panes.get_mut(&uid) else {
            return false;
        };
        let Some(moment) = seen.moment else {
            return false;
        };
        if ap.settling(seen.hash)
            || !seen.away
            || ap.paused.is_some()
            || ap.handed == Some(seen.hash)
        {
            return false;
        }
        if let Some(why) = ap.limit(seen.hash, now) {
            return self.autopilot_handoff(i, uid, seen.hash, why);
        }
        // The end of a turn grants nothing by itself: what the agent then
        // asks for comes back here as a question, through the safe set.
        let checked = match &seen.ask {
            Some(ask) => crate::autopilotsafe::check(ask, seen.dir.as_deref()),
            None => crate::autopilotturn::check(&seen.rows, seen.cols, seen.draft),
        };
        if let Err(why) = checked {
            return self.autopilot_handoff(i, uid, seen.hash, why);
        }
        let ctx = Context {
            goal: ap.goal.clone(),
            screen: seen.rows[seen.rows.len().saturating_sub(SCREEN_ROWS)..].to_vec(),
            ask: match &seen.ask {
                Some(ask) => format!("{ask:?}"),
                None => crate::autopilotturn::TURN_ENDED.to_string(),
            },
            history: ap.log.history(),
        };
        ap.started(now);
        let decider = self.autopilot.decider();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || drop(tx.send(decider(&ctx))));
        let input_ms = self.last_input_ms;
        let ap = self.autopilot.panes.get_mut(&uid).expect("looked up above");
        let (hash, ask) = (seen.hash, seen.ask);
        ap.pending = Some(Pending {
            hash,
            input_ms,
            moment,
            ask,
            rx,
        });
        false
    }
}

#[cfg(test)]
#[path = "autopilottick_tests.rs"]
mod tests;
