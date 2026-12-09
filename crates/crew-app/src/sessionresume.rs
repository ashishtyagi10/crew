//! What a saved pane remembers about the program it was running, so
//! `/restore` can bring that program back rather than an empty shell
//! (`docs/plan/resume-and-agent-skill.md`, part A).
//!
//! Only the format lives here so far. Records come from OSC 7577 reports,
//! checked against the user's trust rules; until those land nothing fills
//! this in, and every pane saves without one, exactly as before.
use serde::{Deserialize, Serialize};

/// The command a pane's program would be resumed with.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Hash, Debug, Default)]
pub(crate) struct SavedResume {
    /// The command line the trust rule rebuilt — never the report's own.
    #[serde(default)]
    pub argv: Vec<String>,
    /// The folder to run it in, when it differs from the pane's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// The name of the trust rule that allowed it (`claude`, `codex`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rule: String,
    /// `/restore` already tried this once. Written BEFORE the spawn, so a
    /// program that crashes crew on resume can't do it again next launch.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tried: bool,
}

#[cfg(test)]
#[path = "sessionresume_tests.rs"]
mod tests;
