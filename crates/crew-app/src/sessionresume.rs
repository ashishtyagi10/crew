//! What a saved pane remembers about the program it was running, so
//! `/restore` can bring that program back rather than an empty shell
//! (`docs/plan/resume-and-agent-skill.md`, part A).
//!
//! Only the format lives here. The saver fills it from a pane's trusted
//! OSC 7577 record (`sessionresumepick`); `/restore` judges it again under
//! the rules in force then and runs it (`sessionresumeopen`).
use serde::{Deserialize, Serialize};

/// The command a pane's program would be resumed with.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Hash, Debug, Default)]
pub(crate) struct SavedResume {
    /// The command line the trust rule rebuilt — never the report's own.
    #[serde(default)]
    pub argv: Vec<String>,
    /// What the program reported (`claude --resume <id>`): with `argv` as
    /// the launch line, `/restore` judges it again, so a rule changed since
    /// the save (a flag now dropped or refused, resume off) takes effect.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub asked: Vec<String>,
    /// The folder to run it in, when it differs from the pane's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// The name of the trust rule that allowed it (`claude`, `codex`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rule: String,
    /// `/restore` already tried this once. Written BEFORE the spawn, so a
    /// program that crashes crew on resume can't do it again next launch;
    /// also saved for a pane whose resumed program reports the same command
    /// within a minute of being resumed, so the same holds across rotation.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tried: bool,
}

#[cfg(test)]
#[path = "sessionresume_tests.rs"]
mod tests;
