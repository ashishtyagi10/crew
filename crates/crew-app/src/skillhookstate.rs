//! Whether a hooks file holds crew's hooks for an agent, for
//! `crew skill status` and for setup's "already current".

use crate::hookagent::Agent;
use crate::skillhooks::{entry, hooks_of, is_crews};
use crate::skilljson::Json;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HookState {
    /// One hook per event in [`Agent::events`], each exactly as this crew
    /// writes it.
    Current,
    /// Some crew hooks, but not that set (an older crew wrote them).
    Outdated,
    Missing,
}

/// Whether `root` holds crew's hooks for `agent`.
pub(crate) fn state(agent: Agent, root: &Json) -> Result<HookState, String> {
    let Some(hooks) = hooks_of(root)? else {
        return Ok(HookState::Missing);
    };
    // (event, entry) for every crew hook in the file.
    let mut found = Vec::new();
    for (event, list) in hooks {
        let Json::Arr(groups) = list else { continue };
        for g in groups {
            if let Some(Json::Arr(hs)) = g.get("hooks") {
                found.extend(hs.iter().filter(|h| is_crews(agent, h)).map(|h| (event, h)));
            }
        }
    }
    let events = agent.events();
    let exact = found.len() == events.len()
        && events.iter().all(|e| {
            found
                .iter()
                .any(|(fe, h)| fe == e && **h == entry(agent, e))
        });
    Ok(match (found.is_empty(), exact) {
        (true, _) => HookState::Missing,
        (false, true) => HookState::Current,
        (false, false) => HookState::Outdated,
    })
}
