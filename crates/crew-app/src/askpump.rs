//! Drives inter-pane `ask` on the winit poll tick: drains socket requests
//! (serve the roster, or resolve+inject a question and register a pending
//! ask), and advances each pending ask's liveness engine against its target
//! pane's captured output — sending a verdict back when it resolves.
//!
//! v1 delivers to TERMINAL panes only (inject the sentinel-wrapped question
//! into the pane's live session, visibly). Non-terminal targets resolve
//! `Unreachable`; swarm-agent delivery is a later phase.
use std::sync::mpsc::Sender;

use crate::app::CrewApp;
use crate::askwait::{Obs, PendingAsk, Step};
use crate::ipc_types::{NoAnswer, Reply, Request};
use crate::pane::PaneContent;

/// Absolute backstop: a single ask never lives longer than this, even if the
/// target keeps emitting unrelated output forever. Liveness normally resolves
/// far sooner.
const CEILING_MS: u64 = 180_000;

impl CrewApp {
    /// Pump inter-pane ask I/O for this tick. Returns true if anything changed
    /// the screen (an injected question, so the caller repaints).
    pub(crate) fn pump_asks(&mut self, now_ms: u64) -> bool {
        let mut changed = false;
        // Drain newly-arrived requests (non-blocking).
        let incoming: Vec<_> = match &self.ipc {
            Some(h) => h.rx.try_iter().collect(),
            None => Vec::new(),
        };
        for inc in incoming {
            changed |= self.service_request(inc.req, inc.reply, now_ms);
        }
        self.tick_pending(now_ms);
        changed
    }

    /// Handle one request: serve the roster, or resolve + inject + register.
    /// Returns true if it injected (screen changed).
    pub(crate) fn service_request(
        &mut self,
        req: Request,
        reply: Sender<Reply>,
        now_ms: u64,
    ) -> bool {
        let (from, to, question, id) = match req {
            Request::Panes { .. } => {
                let panes = crate::panes_roster::roster_of(0, self);
                let _ = reply.send(Reply::Roster { panes });
                return false;
            }
            Request::Broadcast {
                from,
                question,
                id,
                mode,
                ..
            } => return self.service_broadcast(from, question, id, mode, reply, now_ms),
            Request::Ask {
                from,
                to,
                question,
                id,
                ..
            } => (from, to, question, id),
            // Daemon ops belong to the resident's endpoint, not the GUI's ask
            // socket. `Crew::route_request` answers them `Failed` by name and
            // never sends them here; this arm only keeps the match exhaustive.
            Request::DaemonStatus { .. }
            | Request::OpenSession { .. }
            | Request::Sessions { .. }
            | Request::CloseSession { .. }
            | Request::SessionSend { .. }
            | Request::SessionPoll { .. }
            | Request::Channels { .. }
            | Request::Say { .. }
            | Request::Press { .. }
            | Request::Watch { .. }
            | Request::Watching { .. }
            | Request::Unwatch { .. }
            | Request::Snooze { .. }
            | Request::Pane { .. }
            | Request::HostOpen { .. }
            | Request::HostList { .. }
            | Request::HostClose { .. }
            | Request::Attach { .. }
            | Request::PaneEvents { .. } => return false,
        };
        let Some(idx) = crate::askroute::resolve(&self.panes, &to) else {
            let _ = reply.send(Reply::NoAnswer {
                reason: NoAnswer::Unreachable,
                partial: None,
            });
            return false;
        };
        // v1: only terminal panes carry an addressable CLI agent.
        let PaneContent::Terminal(t) = &mut self.panes[idx].content else {
            let _ = reply.send(Reply::NoAnswer {
                reason: NoAnswer::Unreachable,
                partial: None,
            });
            return false;
        };
        // Tap the target's output and inject the visible, sentinel-wrapped
        // question into its live session.
        t.pty.start_capture();
        let wrapped = crate::askroute::wrap(&from, &id, &question);
        let _ = t
            .input
            .write_all(wrapped.as_bytes())
            .and_then(|_| t.input.write_all(b"\n"))
            .and_then(|_| t.input.flush());
        self.pending_asks
            .push((PendingAsk::new(id, idx, now_ms), reply));
        true
    }

    /// Advance every pending ask; resolve and reply on a verdict.
    fn tick_pending(&mut self, now_ms: u64) {
        let mut resolved: Vec<usize> = Vec::new();
        for (i, (ask, reply)) in self.pending_asks.iter_mut().enumerate() {
            // The target's new output this tick (empty if the pane vanished or
            // isn't a terminal any more).
            let new_output = match self.panes.get_mut(ask.target) {
                Some(p) => match &mut p.content {
                    PaneContent::Terminal(t) => t.pty.take_capture(),
                    _ => String::new(),
                },
                None => String::new(),
            };
            let over_ceiling = now_ms.saturating_sub(ask.asked_ms) > CEILING_MS;
            let step = ask.observe(Obs {
                new_output: &new_output,
                idle_transition: over_ceiling, // treat the ceiling like a give-up
                now_ms,
            });
            let verdict = match step {
                Step::Wait => continue,
                Step::Answered(text) => Reply::Answered { text },
                Step::Stalled(partial) => Reply::NoAnswer {
                    reason: NoAnswer::Stalled,
                    partial,
                },
                Step::IdleNoEngage => Reply::NoAnswer {
                    reason: NoAnswer::IdleNoEngage,
                    partial: None,
                },
            };
            let _ = reply.send(verdict);
            // Stop tapping the target's output.
            if let Some(PaneContent::Terminal(t)) =
                self.panes.get_mut(ask.target).map(|p| &mut p.content)
            {
                t.pty.stop_capture();
            }
            resolved.push(i);
        }
        for i in resolved.into_iter().rev() {
            self.pending_asks.remove(i);
        }
    }
}

#[cfg(test)]
#[path = "askpump_tests.rs"]
mod tests;
