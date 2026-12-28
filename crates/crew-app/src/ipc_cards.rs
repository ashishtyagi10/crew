//! The card types the [`crate::ipc_types`] replies are built from: one row of a roster, a
//! session listing, a broadcast answer, a standing intent — and the reason an ask came back empty.
//!
//! Split from the envelope so the protocol file stays the protocol — every new listing adds a
//! struct here and one variant there.
use serde::{Deserialize, Serialize};

/// Why an ask returned without an answer.
#[derive(Serialize, Deserialize, Debug, PartialEq, Clone, Copy)]
pub enum NoAnswer {
    /// Target went idle having produced nothing (no agent, or it ignored us).
    IdleNoEngage,
    /// Target produced output but never closed the sentinel.
    Stalled,
    /// Target was busy on its own work; we didn't disturb it.
    BusyElsewhere,
    /// No pane matched the address.
    Unreachable,
}

/// One pane's outcome within a broadcast reply. `text` is `Some` when it
/// answered; otherwise `no_answer` says why (both never set at once).
#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
pub struct CastAnswer {
    pub pane: String,
    pub label: Option<String>,
    pub text: Option<String>,
    pub no_answer: Option<NoAnswer>,
}

/// One terminal the daemon hosts.
#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
pub struct HostCard {
    /// `pane:N`, the daemon's own numbering.
    pub id: String,
    pub label: String,
    /// Where it was started.
    pub cwd: String,
    pub pid: Option<u32>,
    /// False once its program ended: the pane keeps its last screen until
    /// it is closed.
    pub alive: bool,
    pub cols: u16,
    pub rows: u16,
}

/// One addressable pane in the `crew panes` roster.
#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
pub struct PaneCard {
    pub id: String,
    pub label: Option<String>,
    pub kind: String,
    pub running: Option<String>,
    pub dir: Option<String>,
    pub busy: bool,
    /// The lasting id, `pane:N`. Absent from an older crew's roster.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
    /// What the nav says it is doing (`waiting`, `working`, `failed`,
    /// `done`, `exited`, `idle`). Absent from an older crew's roster.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// The tab it is in, numbered from 1 as the nav numbers them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab: Option<usize>,
    /// The last command's exit code, when the shell (or a `run`) said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit: Option<i32>,
}

/// One program status record (OSC 7501) in `crew pane status`, in the
/// words the `status_changed` events use.
#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
pub struct StatusCard {
    /// `""` for the root record.
    pub id: String,
    pub state: String,
    pub kind: Option<String>,
    /// `0..=100` while working or blocked; `None` is indeterminate.
    pub progress: Option<u8>,
    /// Inherited from the parent record when the report sent none.
    pub app: Option<String>,
    pub title: Option<String>,
    pub msg: Option<String>,
}

/// One OSC 7577 resume record in `crew pane resume`: what a program asked
/// to be started again as. A request only: trust rules decide (resume A5).
#[derive(Serialize, Deserialize, Debug, PartialEq, Clone, Default)]
pub struct ResumeCard {
    /// The process that made the report; the record ends with it.
    pub owner: u32,
    /// The first argv element.
    pub program: String,
    pub argv: Vec<String>,
    /// The folder the program named, if it named one.
    pub cwd: Option<String>,
    /// The owner has exited: the record goes about 2 s after.
    pub exited: bool,
    /// The trust rule that names the command, if one does.
    #[serde(default)]
    pub rule: Option<String>,
    /// The rules let it run.
    #[serde(default)]
    pub trusted: bool,
    /// Why it would not run (`no_rule`, `flag_not_listed`, ...).
    #[serde(default)]
    pub untrusted_reason: Option<String>,
    /// What would run, rebuilt from the rule; empty when untrusted.
    #[serde(default)]
    pub run: Vec<String>,
    /// No report: crew read the session from Claude Code's own files
    /// (`resume.claude_files`, plan A7).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub from_file: bool,
}

/// One session in a [`Reply::Sessions`] listing.
#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
pub struct SessionCard {
    pub id: String,
    pub label: String,
    pub cwd: Option<String>,
    pub alive: bool,
}

/// One standing intent in a [`Reply::Watchlist`] listing. `repeat` is the
/// cadence spelled the way it was typed (`daily`, `every 30m`, `once`) rather
/// than a number, so an older client stays readable if the cadences grow.
#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
pub struct IntentCard {
    pub id: String,
    pub text: String,
    pub to: String,
    pub fire_ms: u64,
    pub repeat: String,
    pub created_ms: u64,
}

/// A pane's autopilot in `crew pane autopilot`: where it stands and what it
/// did (the `/autopilot log` lines, oldest first).
#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
pub struct AutopilotCard {
    pub goal: String,
    /// Why it stopped answering, if it did.
    pub paused: Option<String>,
    /// Answers since it was turned on.
    pub answers: usize,
    pub log: Vec<String>,
}
