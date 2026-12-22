//! The two moments autopilot acts at: a question the agent is blocked on,
//! and the end of the agent's turn, when it sits at its prompt waiting for
//! the next instruction (plan step 3).
//!
//! The end of a turn is the Working → Idle/Done edge `panestate` already
//! tells, for a pane whose foreground program is an agent CLI crew knows
//! (Claude Code, Codex, Gemini) or one that reports its own state (OSC 7501).
//! Never a shell or an editor: typing an instruction into vim is not help.
use crate::pane::{Pane, PaneContent};
use crate::panestate::EntryState;

/// What a pane is waiting for, as autopilot sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Moment {
    /// Blocked on a question or a permission.
    Question,
    /// The agent finished its turn and waits for the next instruction.
    TurnEnded,
}

/// How long an agent's screen must hold still before its turn reads as over.
pub(crate) const TURN_QUIET_MS: u64 = 5_000;

/// The moment `p` is at, if any. `worked` says the agent has worked since
/// autopilot last gave it an instruction: an idle prompt it was never asked
/// to leave is not the end of a turn. `quiet_ms` is how long its screen has
/// held still. `Idle` is only what is left when nothing else is said, so the
/// end of a turn also needs the live screen (not one scrolled back, where a
/// dialog below would read as nothing) to have held still a while.
pub(crate) fn moment(p: &Pane, now: u64, worked: bool, quiet_ms: u64) -> Option<Moment> {
    if crate::blocked::pane_blocked(p, now) {
        return Some(Moment::Question);
    }
    let finished = matches!(
        crate::panestate::state_of(p, now),
        EntryState::Idle | EntryState::Done
    );
    let settled = quiet_ms >= TURN_QUIET_MS && at_bottom(p);
    (worked && finished && settled && is_agent(p)).then_some(Moment::TurnEnded)
}

fn at_bottom(p: &Pane) -> bool {
    matches!(&p.content, PaneContent::Terminal(t) if t.pty.display_offset() == 0)
}

/// Whether `p` is working now (for the `worked` flag).
pub(crate) fn working(p: &Pane, now: u64) -> bool {
    crate::panestate::state_of(p, now) == EntryState::Working
}

/// A terminal whose foreground program is an agent: a known agent CLI, or a
/// program that reports its state. A shell at its prompt, or any other
/// program, is not.
fn is_agent(p: &Pane) -> bool {
    let PaneContent::Terminal(t) = &p.content else {
        return false;
    };
    t.cmd.is_some() && !matches!(crate::panestate::glyph_of(p), '›' | '❯')
}

/// Whether text a person typed sits unsent at the agent's prompt: a line
/// typed now would be joined to it and Enter would send both. An agent's own
/// suggestion there is drawn dim and goes at the first key.
pub(crate) fn draft(p: &Pane, rows: &[String]) -> bool {
    let PaneContent::Terminal(t) = &p.content else {
        return false;
    };
    let at = |r: &String| r.starts_with(['❯', '›', '>']);
    let Some(row) = rows.iter().rposition(at) else {
        return false;
    };
    let typed = rows[row].chars().skip(1).any(|c| !c.is_whitespace());
    typed && !t.pty.dim_from(row, 1)
}

/// Whether an instruction may be typed at the end of a turn on this screen.
pub(crate) fn check(rows: &[String], cols: u16, draft: bool) -> Result<(), String> {
    match crate::autopilotask::of(rows, cols) {
        crate::autopilotask::Ask::Secret => Err("it asks for a password or code".into()),
        _ if draft => Err("text is typed at its prompt, not sent".into()),
        _ => Ok(()),
    }
}

/// What the decider is told the moment is, in place of a dialog's reading.
pub(crate) const TURN_ENDED: &str =
    "TurnEnded: no question is open. The agent finished its turn and waits at its prompt. \
     Compare the developer's goal with what the screen shows is done. If something in the \
     goal is still missing, reply SAY with the instruction that gets it done: tell the agent, \
     in the goal's own terms, what to build, fix or run. If the agent asked how to go on, \
     answer it in that instruction, the way that serves the goal. The requests already on the \
     screen are finished; do not repeat them or the agent's words back. Reply DONE only when \
     the screen shows the whole goal met, and HUMAN only when the developer must decide. \
     KEYS is not an answer here.";

#[cfg(test)]
#[path = "autopilotturn_tests.rs"]
mod tests;
