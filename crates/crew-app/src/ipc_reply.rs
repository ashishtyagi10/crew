//! The GUI's and the daemon's replies, split from `ipc_types` for the line cap.
use serde::{Deserialize, Serialize};

use crate::ipc_cards::{
    AutopilotCard, CastAnswer, HostCard, IntentCard, NoAnswer, PaneCard, ResumeCard, SessionCard,
    StatusCard,
};

/// The GUI's reply to a `Request`.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(tag = "kind")]
pub enum Reply {
    Answered {
        text: String,
    },
    /// `crew pane autopilot`: the pane's autopilot after the act; `None` off.
    Autopilot {
        pane: String,
        card: Option<AutopilotCard>,
    },
    NoAnswer {
        reason: NoAnswer,
        partial: Option<String>,
    },
    Roster {
        panes: Vec<PaneCard>,
    },
    /// The collected outcome of a broadcast ask, one entry per pane reached.
    Cast {
        answers: Vec<CastAnswer>,
    },
    /// A session was opened; `id` is its handle.
    Session {
        id: String,
    },
    /// Every session the daemon owns.
    Sessions {
        sessions: Vec<SessionCard>,
    },
    /// A session was closed. `was_alive` distinguishes "stopped it" from "it
    /// had already died" — the caller cannot tell those apart otherwise.
    Closed {
        id: String,
        was_alive: bool,
    },
    /// Every registered channel kind, and the subset that is usable.
    Channels {
        registered: Vec<String>,
        ready: Vec<String>,
    },
    /// A line was (or was not) delivered to the session's process.
    Sent {
        id: String,
        delivered: bool,
    },
    /// A slice of a session's output. `next` is the cursor to poll from; `dropped`
    /// is how many lines fell off the front of the buffer over the session's life,
    /// so a long-absent client learns it missed some instead of quietly drawing a
    /// false history.
    Events {
        lines: Vec<String>,
        next: usize,
        dropped: usize,
    },
    /// The request was understood but could not be carried out.
    Failed {
        message: String,
    },
    /// A channel's button was pushed, and what it did. `channel`, because `kind` is the serde tag.
    Pressed {
        channel: String,
        did: String,
    },
    /// A standing intent was registered.
    Watched {
        id: String,
        fire_ms: u64,
    },
    /// Everything the daemon is waiting to do, soonest first.
    Watchlist {
        intents: Vec<IntentCard>,
    },
    /// A standing intent was called off. `found` is false when nothing by that
    /// id was standing — a cancel that matched nothing must not report success.
    Unwatched {
        id: String,
        found: bool,
    },
    /// A standing intent was snoozed; `fire_ms` is where it landed, `None` when
    /// nothing by that id was standing.
    Snoozed {
        id: String,
        fire_ms: Option<u64>,
    },
    /// A pane's text (`crew pane capture`). `dropped` counts lines cut off
    /// the front by the capture cap.
    Text {
        pane: String,
        text: String,
        dropped: usize,
    },
    /// A pane act was carried out (`crew pane send|keys`), or the pane
    /// `crew pane run` opened.
    Done {
        pane: String,
    },
    /// `crew pane status`: the pane's program status records, by id.
    Status {
        pane: String,
        records: Vec<StatusCard>,
    },
    /// `crew pane resume`: what the pane's programs asked to be restarted
    /// as (OSC 7577), oldest first.
    Resume {
        pane: String,
        records: Vec<ResumeCard>,
        /// One line per `[resume.trust]` rule left out for a mistake.
        #[serde(default)]
        warnings: Vec<String>,
    },
    /// `crew pane wait`: the run goes on.
    Running {
        pane: String,
    },
    /// `crew pane wait`: the run ended, with its code, or `None` when it ended
    /// without reporting one.
    Ended {
        pane: String,
        code: Option<i32>,
    },
    /// `crew pane events`: the events after the cursor, the cursor to poll
    /// from next, and how many the client missed. `pane` is the filter as
    /// `pane:N`, so the client keeps following a pane its label no longer names.
    PaneEvents {
        pane: Option<String>,
        events: Vec<crate::paneevents::PaneEvent>,
        next: u64,
        dropped: u64,
    },
    /// The address named no pane, or more than one (`candidates`, as `pane:N`).
    NoPane {
        message: String,
        candidates: Vec<String>,
    },
    /// Every terminal the daemon hosts, in the order they were asked for.
    Hosted {
        panes: Vec<HostCard>,
    },
    /// The connection is `pane`'s stream now: frames follow this line.
    Attached {
        pane: String,
    },
    /// The resident daemon's status.
    Daemon {
        pid: u32,
        uptime_s: u64,
        sessions: usize,
        version: String,
    },
}
