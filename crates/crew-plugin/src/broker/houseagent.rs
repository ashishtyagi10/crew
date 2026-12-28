//! The agent that is there when nobody else is.
//!
//! Specialists are invented by a swarm and saved per project, so a new user
//! with one API key and no agent CLI had a provider and an empty roster. A
//! task big enough for a swarm worked; a plain question did not. The router
//! was paid to say `reply`, and the answer was "No specialists yet", as it
//! was for a plan, a commit message, a review and every other single-agent
//! turn. The pane told them to go and get the key they had just entered.
//!
//! So a provider with nobody on it gets smith. It is the last resort by
//! construction: a saved specialist, a manifest agent or an installed CLI
//! means it is not built at all. It is never saved, so the store stays what
//! this project's own runs invented.
use std::collections::HashMap;
use std::sync::Arc;

use super::adapter::Adapter;
use super::apiadapter::ApiAdapter;

/// Its `@`-handle. Not "agent smith": that is the harness's own voice in the
/// pane (`crew exec` logs what that sender says and never prints it as the
/// answer).
pub(crate) const NAME: &str = "smith";

/// What the router, the pane's roster and `/model` show beside the name.
const ROLE: &str = "general: answers questions, does the work itself";

/// Who it is. How to reply and which tools there are is the relay frame's to
/// say, as it is for every specialist.
const SYSTEM: &str = "You are smith, crew's general agent. You answer the \
     user's questions and do their work in this project yourself.";

/// Add smith to `agents` when it is empty. `overrides` pins its model by
/// name, as `/model` does for any other agent. A runtime that will not start
/// leaves the roster empty rather than failing the turn, as
/// `specialist_agents` does.
pub(crate) fn fill(
    agents: &mut Vec<Box<dyn Adapter>>,
    (provider, model): (Arc<dyn crew_hive::Provider>, String),
    overrides: &HashMap<String, String>,
) {
    if !agents.is_empty() {
        return;
    }
    let model = overrides.get(NAME).cloned().unwrap_or(model);
    let built = ApiAdapter::new(NAME, model, ROLE, Some(SYSTEM.into()), provider);
    agents.extend(built.ok().map(|a| Box::new(a) as Box<dyn Adapter>));
}

/// `text` without a leading `@smith` when no agent of that name is on the
/// roster (`names`): the message is then for agent smith itself, who routes
/// it like any plain one. The pane's first card teaches the handle and a
/// swarm's saved cast takes it away, and a dial that finds nobody goes, tag
/// and all, to whoever is first on the roster.
pub(crate) fn addressed(text: String, names: impl FnOnce() -> Vec<String>) -> String {
    let rest = text
        .strip_prefix('@')
        .and_then(|t| t.split_once(char::is_whitespace))
        .filter(|(who, _)| who.eq_ignore_ascii_case(NAME))
        .map(|(_, rest)| rest.trim().to_string());
    match rest {
        Some(rest) if !rest.is_empty() && !names().iter().any(|n| n == NAME) => rest,
        _ => text,
    }
}

/// Whether `info` is smith standing in, not a specialist some plan happened
/// to name so. A swarm's roster leaves it out: the cast has taken over, also
/// where the cast could not be saved and discovery still finds nobody.
pub(crate) fn stands_in(info: &crate::AgentInfo) -> bool {
    info.name == NAME && info.role == ROLE
}

#[cfg(test)]
#[path = "houseagent_tests.rs"]
mod tests;
