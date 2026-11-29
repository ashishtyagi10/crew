//! Agent smith's word that a model chain fell through.
//!
//! WHY: a provider's chain (`CREW_DASHSCOPE_MODEL="qwen-max,qwen-flash"`)
//! moved to its next model on any failure and said nothing, so the model
//! asked for could be gone for good while every reply, and its bill, came
//! from another. The provider now records what it skipped
//! (`Completion::fell_back`), and smith says so under the agent's reply —
//! ONCE per agent a turn: a chain whose first model is gone falls through on
//! every call, and a line per call would bury the answers between them.
//!
//! The same row says what Claude Code's settings refused on the reply
//! (`Usage::refused`), and the calls a final answer held that never ran
//! (`Usage::not_run`), and — once a session — a served model's shutdown
//! date (`Usage::retiring`, `sunsetsaid`): verdicts of smith's, filed like the others, rather
//! than sentences appended to the agent's answer.
use super::adapter::Usage;
use super::relay::msg;
use crate::PluginEvent;

/// `qwen-flash · qwen-max: <why>`: the model that answered, then what its
/// chain skipped to reach it; empty when nothing was skipped.
pub(crate) fn detail(c: &crew_hive::Completion) -> String {
    let served = match c.model.as_str() {
        "" => "another model",
        m => m,
    };
    match c.fell_back.as_str() {
        "" => String::new(),
        skipped => format!("{served} \u{b7} {skipped}"),
    }
}

/// The agents smith has told, this turn, that their chain fell through.
#[derive(Default)]
pub(crate) struct Told(Vec<String>);

impl Told {
    /// Smith's line for `agent`'s reply usage `u` — `fell back to qwen-flash
    /// · qwen-max: <why>` — the first time `agent` falls back this turn,
    /// then every refusal the reply met (`Usage::refused`), each call's own,
    /// then the calls its final answer never ran (`Usage::not_run`), then what
    /// it said it was unsure of (`Usage::unsure`), then a
    /// served model's shutdown date the first time this session (`Usage::
    /// retiring`); `None`
    /// when none has anything to say.
    pub(crate) fn line(&mut self, agent: &str, u: &Usage) -> Option<PluginEvent> {
        let fell = !u.fell_back.is_empty() && !self.0.iter().any(|a| a == agent);
        let mut rows = Vec::new();
        if fell {
            self.0.push(agent.to_string());
            rows.push(format!("fell back to {}", u.fell_back));
        }
        if !u.refused.is_empty() {
            rows.push(u.refused.clone());
        }
        if !u.not_run.is_empty() {
            rows.push(u.not_run.clone());
        }
        if !u.unsure.is_empty() {
            rows.push(u.unsure.clone());
        }
        if !u.decided.is_empty() {
            rows.push(u.decided.clone());
        }
        if super::sunsetsaid::first_in_session(&u.retiring) {
            rows.push(u.retiring.clone());
        }
        (!rows.is_empty()).then(|| msg("agent smith", rows.join("\n")))
    }
}

#[cfg(test)]
#[path = "fellback_tests.rs"]
mod tests;
