//! A task's answer when no ONE card holds it.
//!
//! WHY: whoever reads a task's events for its answer takes the last card, and that is right for a
//! relay, a merge step and a lead's closing answer. A swarm nobody merged (the closing call was
//! cut or refused, or none may run) ends on one worker's part, and every card of a fan is one
//! sub-agent's (`metatag::SUB`). So `crew exec` printed a part of the answer and exited 0, or
//! printed nothing after a fan everyone had answered. The broker knows what the cards were, so
//! it says it, in one event, and only then: any other task sends what it always sent.
use crate::PluginEvent;

use super::turnend::unanswered;

/// A swarm's: `parts` are the finished ones nothing merged, `(title, output)`. A worker lost
/// (`gap`), or a part that is itself no answer, and they are what there is, not the whole.
pub(super) fn swarm(parts: &[(String, String)], gap: bool) -> PluginEvent {
    // A call the worker's answer never ran is smith's row, never the worker's words (`swarmmsg`).
    let said: Vec<(String, String)> = parts
        .iter()
        .map(|(title, text)| (title.clone(), crew_hive::tools::split_note(text).0))
        .collect();
    let whole = !gap && !said.iter().any(|(_, t)| unanswered(t));
    event(&said.iter().collect::<Vec<_>>(), whole)
}

/// A fan's: each agent answered the same question, so whoever did is enough. A reply its model
/// died in is left out, unless there is no other.
pub(super) fn fan(replies: &[(String, String)]) -> PluginEvent {
    let (none, whole): (Vec<_>, Vec<_>) = replies.iter().partition(|(_, t)| unanswered(t));
    match whole.is_empty() {
        true => event(&none, false),
        false => event(&whole, true),
    }
}

/// One part is its text; several stand each under its name. Never clipped: a script reads this,
/// where the thread's copy (`swarmturn`) goes into a prompt.
fn event(parts: &[&(String, String)], whole: bool) -> PluginEvent {
    let text = match parts {
        [(_, one)] => one.trim().to_owned(),
        many => many
            .iter()
            .map(|(name, text)| format!("## {name}\n{}", text.trim()))
            .collect::<Vec<_>>()
            .join("\n\n"),
    };
    PluginEvent::Answer {
        whole: whole && parts.iter().any(|(_, t)| !t.trim().is_empty()),
        text,
        meta: String::new(),
    }
}

#[cfg(test)]
#[path = "wholeanswer_tests.rs"]
mod tests;
