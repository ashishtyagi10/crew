//! Confirm-to-close for ONE pane that is running something: the first close
//! request on a busy pane arms a short window for THAT pane and says what is
//! at stake; a second on the same pane inside it closes. An idle pane closes
//! at once, as before.
//!
//! Quit already asks (`quit`), but Cmd+W and the card's × sit one stray press
//! from killing a `vim`, a build or an agent mid-turn, and the × is the easier
//! one to hit by accident. Only user doors come through here (the chord, the ×,
//! a chat's own `/exit`); a program exiting or a bulk `/close all`, which has
//! its own ask, call `close_pane` directly.
use std::time::{Duration, Instant};

use crate::app::CrewApp;
use crate::pane::{Pane, PaneContent};

/// How long the "close again" confirmation stays armed.
pub(crate) const CLOSE_WINDOW: Duration = Duration::from_secs(2);

/// What a close request should do.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CloseCall {
    Close,
    Arm,
}

/// Close now when the pane is idle, or when this same pane (`id`) was armed
/// within the window; otherwise arm. A different pane never rides on another's
/// arm: it re-arms, so one press cannot confirm a close it never asked about.
pub(crate) fn close_decision(
    busy: bool,
    armed: Option<(u64, Instant)>,
    id: u64,
    now: Instant,
) -> CloseCall {
    let confirmed = armed.is_some_and(|(a, t)| a == id && now.duration_since(t) < CLOSE_WINDOW);
    if !busy || confirmed {
        CloseCall::Close
    } else {
        CloseCall::Arm
    }
}

/// The arm's key for pane `idx`. `born_ms` alone collides when one loop
/// spawns several panes (session restore), and then a press on B confirmed
/// A's arm; the index breaks the tie. An index that shifts in between only
/// re-arms, which fails safe.
pub(crate) fn arm_key(born_ms: u64, idx: usize) -> u64 {
    born_ms.wrapping_mul(1024).wrapping_add((idx % 1024) as u64)
}

/// The prompt: names the program (or agent) the close would end.
pub(crate) fn close_prompt(what: &str, agent: bool) -> String {
    let how = if agent { "working" } else { "still running" };
    format!("close again to stop {what} — it's {how}")
}

impl CrewApp {
    /// What closing pane `idx` would end, as `(name, is_agent)`; `None` when idle.
    fn busy_what(&self, idx: usize) -> Option<(String, bool)> {
        match &self.panes.get(idx)?.content {
            PaneContent::Terminal(t) => {
                let pid = t.pty.foreground_pid()?;
                let name = self.procnames.name(pid);
                Some((name.unwrap_or_else(|| "its program".into()), false))
            }
            // A dropped broker leaves a chat "busy" with nothing working.
            PaneContent::Chat(c) if c.is_busy() && c.connected => Some(("smith".into(), true)),
            PaneContent::Swarm(s) if s.is_busy() => Some(("the swarm".into(), true)),
            _ => None,
        }
    }

    /// The user-facing close: guarded for a busy pane. Returns what
    /// [`CrewApp::close_pane`] does (`true` = the app should exit).
    pub fn request_close(&mut self, idx: usize) -> bool {
        let busy = self
            .config
            .confirm_close
            .then(|| self.busy_what(idx))
            .flatten();
        let id = self
            .panes
            .get(idx)
            .map_or(0, |p: &Pane| arm_key(p.born_ms, idx));
        let now = Instant::now();
        if close_decision(busy.is_some(), self.close_armed, id, now) == CloseCall::Arm {
            if let Some((what, agent)) = busy {
                self.close_armed = Some((id, now));
                self.set_status(close_prompt(&what, agent));
                return false;
            }
        }
        self.close_armed = None;
        self.close_pane(idx)
    }
}

#[cfg(test)]
#[path = "closeguard_tests.rs"]
mod tests;
