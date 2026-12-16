//! The agents `crew skill setup` and `crew hook` know (resume plan B2–B4):
//! what crew's hook command looks like for each, which events it hooks,
//! the resume command it reports and the process that owns a session.
//!
//! Codex facts are from its docs (learn.chatgpt.com/docs/hooks and
//! build-skills, read 2026-12-15), not from a running Codex: none is
//! installed on the Mac this was written on.
//! - `SessionStart` gets `session_id` and `cwd` on stdin, and its plain
//!   stdout is added as developer context, as in Claude Code;
//! - `SessionEnd` exists, but its `reason` is always `other`, so a quit
//!   cannot be told from a closing pane. crew does not hook it: when Codex
//!   exits, its record goes with the owner (the 2 s linger);
//! - session ids are UUIDs (v7 in `~/.codex/session_index.jsonl`), resumed
//!   with `codex resume <id>`, which the built-in codex rule trusts.

/// One agent crew installs a skill and hooks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Agent {
    Claude,
    Codex,
}

impl Agent {
    /// The agent from its command-line word.
    pub(crate) fn parse(word: &str) -> Option<Agent> {
        match word {
            "claude" => Some(Agent::Claude),
            "codex" => Some(Agent::Codex),
            _ => None,
        }
    }

    /// The command-line word, and the agent's program name.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Agent::Claude => "claude",
            Agent::Codex => "codex",
        }
    }

    /// The events crew hooks, in the order setup adds them. Claude Code:
    /// the resume pair (it reports working, blocked and done itself over
    /// OSC 7501, seen in 2.1.348). Codex: only the start, since its end
    /// cannot tell a quit from a closing pane.
    pub(crate) fn events(self) -> &'static [&'static str] {
        match self {
            Agent::Claude => &["SessionStart", "SessionEnd"],
            Agent::Codex => &["SessionStart"],
        }
    }

    /// The command that brings `session` back, as the hook reports it.
    pub(crate) fn resume_argv(self, session: &str) -> Vec<String> {
        let mut argv = vec![self.word().to_string()];
        if self == Agent::Claude {
            argv.push("--resume".into());
        } else {
            argv.push("resume".into());
        }
        argv.push(session.to_string());
        argv
    }

    /// Whether a process `name` is this agent's own program.
    pub(crate) fn owns(self, name: &str) -> bool {
        let w = self.word();
        name == w
            || name
                .strip_suffix(".exe")
                .or_else(|| name.strip_suffix(".EXE"))
                .is_some_and(|n| n.eq_ignore_ascii_case(w))
    }
}

#[cfg(test)]
#[path = "hookagent_tests.rs"]
mod tests;
