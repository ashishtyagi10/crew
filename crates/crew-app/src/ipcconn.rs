//! One client connection of the IPC endpoint, on its own thread (split from
//! [`crate::ipc`] for the line cap).
use std::io::{BufRead, BufReader};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;

use crate::ipc::{Incoming, IpcStream};
use crate::ipc_types::{Reply, Request};

/// Requests answered on the connection's own thread, past the endpoint
/// owner's queue: ones that keep the connection, or that must not wait for
/// whatever the owner is in the middle of.
pub(crate) trait Door: Send + Sync {
    fn takes(&self, req: &Request) -> bool;
    /// The connection is `serve`'s from here on. `from` is its reading end,
    /// and may already hold bytes that came after the request line.
    fn serve(&self, req: Request, from: BufReader<IpcStream>, stream: IpcStream);
}

/// Read one JSON request line, hand it to the app, block for the verdict, and
/// write it back. Bounded so a dead app can't wedge the handler forever.
pub(crate) fn handle_conn(stream: IpcStream, tx: Sender<Incoming>, door: Option<Arc<dyn Door>>) {
    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(300)));
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
        return;
    }
    let req: Request = match serde_json::from_str(line.trim()) {
        Ok(r) => r,
        Err(_) => {
            // An op this build does not know (a newer `crew`): say so.
            if let Some(reply) = crate::ipcwire::unknown_op(line.trim()) {
                crate::ipcwire::write_reply(stream, &reply);
            }
            return;
        }
    };
    if let Some(door) = door.filter(|d| d.takes(&req)) {
        return door.serve(req, reader, stream);
    }
    let (reply_tx, reply_rx) = channel::<Reply>();
    if tx
        .send(Incoming {
            req,
            reply: reply_tx,
        })
        .is_err()
    {
        return; // app gone
    }
    // Wait for the app's verdict (the app runs the adaptive wait; a hard cap
    // here is just a backstop against a wedged app).
    if let Ok(reply) = reply_rx.recv_timeout(std::time::Duration::from_secs(300)) {
        crate::ipcwire::write_reply(stream, &reply);
    }
}
