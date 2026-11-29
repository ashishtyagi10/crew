//! How freely a pane's tool calls run — split from `protocol` so the wire
//! enum stays under its line budget.
use serde::{Deserialize, Serialize};

/// How freely a pane's tool calls run, cycled with Shift+Tab in the pane
/// (Claude Code's permission modes, on crew's read / reversible /
/// irreversible tiers). It only governs a person at a pane: a channel or a
/// trigger keeps the gate it always had.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalMode {
    /// Everything runs — the person who typed the task is the approval, and
    /// the checkpoint is the undo — except the few commands no checkpoint can
    /// put back (a force-push, `rm -rf` outside the project, `sudo`…), which
    /// ask first (`danger`).
    #[default]
    Auto,
    /// File edits run; a command that cannot be undone asks first.
    Edits,
    /// Anything that changes something asks first; reads run.
    Ask,
    /// Read-only: nothing that changes anything runs, and the agent is told
    /// to describe the change instead.
    Plan,
    /// Nothing asks, ever — the dangerous few included.
    Yolo,
}

impl ApprovalMode {
    /// Shift+Tab's order: from the default, a step stricter each press, then
    /// YOLO, then round again.
    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::Edits,
            Self::Edits => Self::Ask,
            Self::Ask => Self::Plan,
            Self::Plan => Self::Yolo,
            Self::Yolo => Self::Auto,
        }
    }
}
