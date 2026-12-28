//! How a client reaches the terminals in [`super::host`]: open, list and
//! close are one line each way; `Attach` keeps the connection, which becomes
//! the terminal's stream.
//!
//! All of it runs on the asking connection's own thread, never on the
//! daemon's loop: a stream lasts as long as its client does, and the loop
//! may be waiting on a channel.
use std::io::BufReader;

use crew_term::{GridSize, PANE_STREAM_V};

use super::host::Hosts;
use crate::ipc::IpcStream;
use crate::ipc_types::{Reply, Request};
use crate::ipcconn::Door;

fn answer(hosts: &Hosts, req: Request) -> Reply {
    match req {
        Request::HostOpen {
            argv,
            label,
            cwd,
            cols,
            rows,
            ..
        } => match hosts.open(&argv, label, cwd, GridSize { cols, rows }) {
            Ok(uid) => Reply::Done {
                pane: crate::paneaddr::format(uid),
            },
            Err(message) => Reply::Failed { message },
        },
        Request::HostList { .. } => Reply::Hosted {
            panes: hosts.cards(),
        },
        Request::HostClose { pane, .. } => {
            match crate::paneaddr::parse(&pane).and_then(|uid| hosts.close(uid)) {
                Some(was_alive) => Reply::Closed {
                    id: pane,
                    was_alive,
                },
                None => no_pane(&pane),
            }
        }
        other => crate::ipcwire::not_served_here(&other),
    }
}

fn no_pane(pane: &str) -> Reply {
    Reply::Failed {
        message: format!("no such hosted pane: {pane}"),
    }
}

impl Door for Hosts {
    fn takes(&self, req: &Request) -> bool {
        matches!(
            req,
            Request::HostOpen { .. }
                | Request::HostList { .. }
                | Request::HostClose { .. }
                | Request::Attach { .. }
        )
    }

    fn serve(&self, req: Request, from: BufReader<IpcStream>, stream: IpcStream) {
        let Request::Attach {
            pane, stream: v, ..
        } = req
        else {
            return crate::ipcwire::write_reply(stream, &answer(self, req));
        };
        if v != PANE_STREAM_V {
            let message = format!(
                "this crew daemon speaks pane stream {PANE_STREAM_V}, not {v}: \
                 it and this crew are different versions"
            );
            return crate::ipcwire::write_reply(stream, &Reply::Failed { message });
        }
        let Some(host) = crate::paneaddr::parse(&pane).and_then(|uid| self.find(uid)) else {
            return crate::ipcwire::write_reply(stream, &no_pane(&pane));
        };
        let Ok(line) = stream.try_clone() else { return };
        crate::ipcwire::write_reply(line, &Reply::Attached { pane });
        // How a client left is its own business; the pane goes on.
        let _ = crew_term::serve_pane(&host, from, stream);
    }
}
