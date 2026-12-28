//! Wire types for the inter-pane `ask` IPC — the transport-agnostic envelope
//! shared by the `crew ask`/`crew panes` client and the running GUI. Defined
//! independently of the Unix socket so a network relay can carry the identical
//! bytes in a future federated build (see docs/vision/sentinel-network.md).
use serde::{Deserialize, Serialize};

pub use crate::ipc_cards::{
    CastAnswer, IntentCard, NoAnswer, PaneCard, ResumeCard, SessionCard, StatusCard,
};
pub use crate::ipc_reply::Reply;

/// Protocol version, bumped on any incompatible envelope change.
/// 2: a crew answers an op it cannot serve with `Failed` instead of closing in
/// silence, and only `Ask`, `Broadcast` and `Panes` cross the relay.
pub const PROTOCOL_V: u32 = 2;

/// How a broadcast ask (`crew ask --all` / `--any`) settles across the panes
/// it reaches. The fan-out and per-pane liveness are identical; only the
/// stopping rule differs — the v2 resolver widens one address to a set (see
/// docs/vision/sentinel-network.md).
#[derive(Serialize, Deserialize, Debug, PartialEq, Clone, Copy)]
pub enum CastMode {
    /// Ask every eligible pane; wait for them all and return every answer.
    All,
    /// Ask every eligible pane; the first real answer wins, the rest are dropped.
    Any,
}

/// A request from a client (`crew ask` / `crew panes`) to the GUI.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(tag = "op")]
pub enum Request {
    /// Ask the agent in pane `to` a `question`; `id` namespaces the sentinel.
    Ask {
        v: u32,
        from: String,
        to: String,
        question: String,
        id: String,
    },
    /// Broadcast one `question` to every eligible pane; `mode` sets the stop
    /// rule, `id` namespaces the per-pane sentinels.
    Broadcast {
        v: u32,
        from: String,
        question: String,
        id: String,
        mode: CastMode,
    },
    /// List the addressable panes.
    Panes { v: u32 },
    /// Open an agent session owned by the daemon (not by the pane that asked).
    OpenSession {
        v: u32,
        label: String,
        cwd: Option<String>,
    },
    /// List the daemon's sessions, dead ones included.
    Sessions { v: u32 },
    /// Close one session by id.
    CloseSession { v: u32, id: String },
    /// Write one line to a session's agent process.
    SessionSend { v: u32, id: String, line: String },
    /// Read a session's output from an absolute cursor. A client that died and
    /// came back polls from the cursor it last saw and is handed what it missed.
    SessionPoll { v: u32, id: String, after: usize },
    /// List the daemon's channels: every way in, and which are usable.
    Channels { v: u32 },
    /// Send one message out through a channel, addressed `kind:rest`.
    Say { v: u32, to: String, text: String },
    /// Register a standing intent: work the daemon does later, on its own.
    /// `repeat_secs` is `None` for a one-shot. The time is absolute epoch ms —
    /// "tomorrow 9am" is resolved by the client, where the user's clock is.
    Watch {
        v: u32,
        text: String,
        to: String,
        fire_ms: u64,
        repeat_secs: Option<u64>,
    },
    /// Push a channel's button (voice's push-to-talk); `kind` names the channel, whose button it is.
    Press { v: u32, kind: String },
    /// List what the daemon is waiting to do.
    Watching { v: u32 },
    /// Call one standing intent off by id.
    Unwatch { v: u32, id: String },
    /// Push one standing intent's next firing by `delay_ms` from the daemon's now.
    Snooze { v: u32, id: String, delay_ms: u64 },
    /// Ask the resident daemon what it is: pid, uptime, live session count.
    /// Served on the daemon endpoint only — the GUI's ask socket does not
    /// answer it, and the daemon does not answer the ask ops.
    DaemonStatus { v: u32 },
    /// Act on one pane (`crew pane send|keys|capture`). `pane` is an address
    /// ([`crate::paneaddr`]); `None` is the focused pane.
    Pane {
        v: u32,
        pane: Option<String>,
        act: crate::paneops::PaneAct,
    },
    /// Events after cursor `after` (`None`: from now on), for one pane when
    /// `pane` names it, focus moves only with `all` (`crew pane events`).
    PaneEvents {
        v: u32,
        after: Option<u64>,
        pane: Option<String>,
        all: bool,
    },
    /// Host a terminal in the daemon, where it outlives every client
    /// (docs/plan/pane-server.md). An empty `argv` is a login shell; no
    /// `cwd` is the home directory.
    HostOpen {
        v: u32,
        argv: Vec<String>,
        label: Option<String>,
        cwd: Option<String>,
        cols: u16,
        rows: u16,
    },
    /// List the daemon's terminals, those whose program ended included.
    HostList { v: u32 },
    /// End a hosted terminal and its program.
    HostClose { v: u32, pane: String },
    /// Turn this connection into the stream of hosted terminal `pane`:
    /// `Attached`, then frames both ways. `stream` is the frames' version
    /// (`crew_term::PANE_STREAM_V`).
    Attach { v: u32, pane: String, stream: u32 },
}

impl Request {
    /// A `DaemonStatus` stamped with the current protocol version.
    pub fn daemon_status() -> Self {
        Request::DaemonStatus { v: PROTOCOL_V }
    }
}

#[cfg(test)]
#[path = "ipc_types_tests.rs"]
mod tests;
