//! What one agent hook event means to crew (resume plan B3, B4): the
//! context to print and the resume report to sign. Pure:
//! [`crate::hookcli`] reads the environment and does the I/O. Codex's
//! events are the same as Claude Code's except `SessionEnd`, which crew
//! ignores there (see [`crate::hookagent`]).
//!
//! Checked against Claude Code 2.1.348 in a crew pane (2026-12-15), with a
//! hook that logged its stdin:
//! - every payload carries `session_id` and `cwd`; `/clear` starts a new
//!   session, and `SessionStart` comes again with the new id;
//! - `SessionEnd` gives `reason` `prompt_input_exit` for `/exit`, `clear`
//!   for `/clear` and `other` for SIGHUP, which is what a closing pane or a
//!   quitting crew sends. So only a quit clears: a restart must keep it;
//! - Claude Code writes its own OSC 7501 (idle, working, blocked with
//!   "approve Bash: …", done), so the hook reports no status. A
//!   `Notification` hook comes about 6 s late and has only "Claude needs
//!   your permission" to say, which overwrote the better message;
//! - only `SessionStart` and `UserPromptSubmit` add their stdout to the
//!   conversation, so every other event prints nothing.
use serde_json::Value;

use crate::hookagent::Agent;

/// What the hook does for one event.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Plan {
    /// Text for stdout, which Claude Code adds to the conversation.
    pub context: Option<String>,
    pub resume: Option<Ask>,
}

/// The resume report to sign.
#[derive(Debug, PartialEq)]
pub(crate) enum Ask {
    /// The agent's resume command for `session` (`claude --resume <id>`,
    /// `codex resume <id>`), run in `cwd`.
    Resume {
        session: String,
        cwd: Option<String>,
    },
    /// The user quit: nothing to bring back.
    Clear,
}

/// The plan for `agent`'s `event` with its stdin `payload`, in crew pane
/// `pane`.
pub(crate) fn plan(agent: Agent, event: &str, payload: &Value, pane: &str) -> Plan {
    let text = |k: &str| payload.get(k).and_then(Value::as_str);
    match event {
        "SessionStart" => Plan {
            context: Some(context(pane)),
            resume: text("session_id")
                .filter(|s| !s.is_empty())
                .map(|s| Ask::Resume {
                    session: s.to_string(),
                    cwd: text("cwd").map(str::to_string),
                }),
        },
        // `other` is also SIGHUP: crew quitting must not forget the session.
        // Codex's reason is always `other`, so it never clears.
        "SessionEnd" if agent == Agent::Claude => match text("reason") {
            Some("prompt_input_exit" | "logout") => Plan {
                resume: Some(Ask::Clear),
                ..Plan::default()
            },
            _ => Plan::default(),
        },
        _ => Plan::default(),
    }
}

/// What the agent is told at the start of a session.
pub(crate) fn context(pane: &str) -> String {
    format!(
        "You are running in crew pane {pane} ($CREW_PANE). Run `crew skill show` \
         for the commands that open, read and drive crew panes."
    )
}

#[cfg(test)]
#[path = "hookclaude_tests.rs"]
mod tests;
