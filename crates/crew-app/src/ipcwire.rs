//! Protocol 2 rules for the ask socket (docs/plan/pane-control.md, D6 and D7).
//!
//! - Every request names its op, so a crew that cannot serve one says so
//!   instead of closing the connection in silence.
//! - Only `Ask`, `Broadcast` and `Panes` cross the federation relay. The relay is
//!   plaintext TCP, and the pane-driving ops would turn it into remote code
//!   execution.
//! - A client tells "no crew is listening" apart from "a crew answered
//!   nothing", which is what an older crew does with an op it cannot parse.
use std::io::{BufRead, BufReader, Write};
use std::path::Path;

use crate::ipc_types::{Reply, Request};

impl Request {
    /// The op's name, exactly as it is spelled on the wire (`"op":"Ask"`).
    /// Exhaustive, so a new op must be named here.
    pub(crate) fn op(&self) -> &'static str {
        match self {
            Request::Ask { .. } => "Ask",
            Request::Broadcast { .. } => "Broadcast",
            Request::Panes { .. } => "Panes",
            Request::OpenSession { .. } => "OpenSession",
            Request::Sessions { .. } => "Sessions",
            Request::CloseSession { .. } => "CloseSession",
            Request::SessionSend { .. } => "SessionSend",
            Request::SessionPoll { .. } => "SessionPoll",
            Request::Channels { .. } => "Channels",
            Request::Say { .. } => "Say",
            Request::Watch { .. } => "Watch",
            Request::Press { .. } => "Press",
            Request::Watching { .. } => "Watching",
            Request::Unwatch { .. } => "Unwatch",
            Request::Snooze { .. } => "Snooze",
            Request::DaemonStatus { .. } => "DaemonStatus",
            Request::Pane { .. } => "Pane",
            Request::PaneEvents { .. } => "PaneEvents",
            Request::HostOpen { .. } => "HostOpen",
            Request::HostList { .. } => "HostList",
            Request::HostClose { .. } => "HostClose",
            Request::Attach { .. } => "Attach",
        }
    }

    /// Whether the federation relay may carry this request to another host.
    /// No wildcard arm: a new op does not cross until someone decides it may.
    pub(crate) fn crosses_relay(&self) -> bool {
        match self {
            Request::Ask { .. } | Request::Broadcast { .. } | Request::Panes { .. } => true,
            Request::OpenSession { .. }
            | Request::Sessions { .. }
            | Request::CloseSession { .. }
            | Request::SessionSend { .. }
            | Request::SessionPoll { .. }
            | Request::Channels { .. }
            | Request::Say { .. }
            | Request::Watch { .. }
            | Request::Press { .. }
            | Request::Watching { .. }
            | Request::Unwatch { .. }
            | Request::Snooze { .. }
            | Request::DaemonStatus { .. }
            | Request::Pane { .. }
            | Request::HostOpen { .. }
            | Request::HostList { .. }
            | Request::HostClose { .. }
            | Request::Attach { .. }
            | Request::PaneEvents { .. } => false,
        }
    }
}

/// The reply to an op this endpoint knows but does not serve.
pub(crate) fn not_served_here(req: &Request) -> Reply {
    Reply::Failed {
        message: format!(
            "the crew app does not serve {}: it belongs to the crew daemon",
            req.op()
        ),
    }
}

/// The reply to a request line that would not parse but names an op: either
/// an op this build does not know (a newer `crew` talking to an older running
/// crew) or a known op whose fields do not fit. `None` when the line is not a
/// request at all (no `op` field), which still closes in silence.
pub(crate) fn unknown_op(line: &str) -> Option<Reply> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    let op = v.get("op")?.as_str()?;
    // A `Pane` request names its act too: `Pane Run` from a later `crew`.
    let act = v
        .get("act")
        .and_then(|a| a.as_object()?.keys().next().cloned());
    let op = match (op, act) {
        ("Pane", Some(act)) => format!("Pane {act}"),
        (op, _) => op.to_string(),
    };
    // serde names an unknown tag "unknown variant"; anything else is a known op.
    let unknown = serde_json::from_value::<Request>(v.clone())
        .err()
        .is_some_and(|e| e.to_string().contains("unknown variant"));
    let message = if unknown {
        format!(
            "{UNKNOWN} {op}: it is older than the command that sent it \
             (update crew, then /restart)"
        )
    } else {
        format!("could not read this {op} request: crew and this command may be different versions")
    };
    Some(Reply::Failed { message })
}

/// How a crew starts its reply to an op it does not know. A client that sees
/// it knows the running crew is older than itself (`crew pane` exits 4).
pub(crate) const UNKNOWN: &str = "this crew does not know";

/// Why a call got no reply.
#[derive(Debug, PartialEq)]
pub(crate) enum Miss {
    /// Nothing is listening at the path.
    NotRunning,
    /// Something listened, then closed without a reply it could read.
    NoReply,
}

/// Send one request to the socket at `path` and read the one-line reply.
pub(crate) fn call(path: &Path, req: &Request) -> Result<Reply, Miss> {
    call_within(path, req, None)
}

/// [`call`], giving up on the reply after `wait` (`None`: no limit). A
/// named pipe ignores it: there [`crate::ipc::IpcStream::set_read_timeout`]
/// is a no-op.
pub(crate) fn call_within(
    path: &Path,
    req: &Request,
    wait: Option<std::time::Duration>,
) -> Result<Reply, Miss> {
    let mut stream = crate::ipc::IpcStream::connect(path).map_err(|_| Miss::NotRunning)?;
    let _ = stream.set_read_timeout(wait);
    let json = serde_json::to_string(req).map_err(|_| Miss::NoReply)?;
    let sent = stream
        .write_all(json.as_bytes())
        .and_then(|_| stream.write_all(b"\n"))
        .and_then(|_| stream.flush());
    sent.map_err(|_| Miss::NoReply)?;
    let mut line = String::new();
    BufReader::new(&mut stream)
        .read_line(&mut line)
        .map_err(|_| Miss::NoReply)?;
    serde_json::from_str(line.trim()).map_err(|_| Miss::NoReply)
}

/// Write `reply` as one JSON line and flush: the server's half of [`call`].
pub(crate) fn write_reply(mut s: crate::ipc::IpcStream, reply: &Reply) {
    if let Ok(json) = serde_json::to_string(reply) {
        let _ = s
            .write_all(json.as_bytes())
            .and_then(|_| s.write_all(b"\n"));
        let _ = s.flush();
    }
}

#[cfg(test)]
#[path = "ipcwire_tests.rs"]
mod tests;

#[cfg(all(test, unix))]
#[path = "ipcwire_pane_tests.rs"]
mod pane_tests;
