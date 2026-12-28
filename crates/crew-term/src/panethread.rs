//! A [`HostedPane`] on a thread of its own, which sleeps until the program
//! prints or a client asks for something. No timer runs for an idle pane,
//! and an echo waits on no poll.
//!
//! Clients PULL: [`PaneHandle::next`] waits for the next batch, and until a
//! client asks again, what it is owed stays in the pane's own capped queue.
//! A batch pushed into a channel instead would leave that queue empty, and a
//! client that stopped reading would grow the channel without end.
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::{ClientId, GridSize, HostedPane, PaneEvent};

/// How long after output to look once more: an unended synchronized update
/// is ended for the program 150 ms in, and nothing rings for that.
const SETTLE: Duration = Duration::from_millis(200);

enum Msg {
    /// The pty's reader queued output, or reached its end.
    Output,
    Attach(Hangup, Sender<Attached>),
    Next(ClientId, Sender<Vec<PaneEvent>>),
    Detach(ClientId),
    Resize(GridSize),
    Close,
    #[cfg(all(test, unix))]
    Look(Box<dyn FnOnce(&HostedPane) + Send>),
}

/// Runs when the pane is done with a client, however that comes about (it
/// left, the pane closed, the pane's thread died).
struct Hangup(Option<Box<dyn FnOnce() + Send>>);

impl Drop for Hangup {
    fn drop(&mut self) {
        if let Some(f) = self.0.take() {
            f();
        }
    }
}

/// A client's place in a pane, and its way to type into the program. Input
/// goes straight to the pty, so Ctrl+C does not wait behind a flood.
pub struct Attached {
    pub id: ClientId,
    pub input: Box<dyn Write + Send>,
}

/// The way to a pane on its thread. Dropping every handle does not end the
/// pane, since outliving whoever looks at it is its point:
/// [`close`](Self::close) does.
#[derive(Clone)]
pub struct PaneHandle(Sender<Msg>);

impl PaneHandle {
    /// Give `pane` its thread.
    pub fn spawn(pane: HostedPane) -> std::io::Result<Self> {
        let (tx, rx) = channel();
        // One ring outstanding at a time, however fast the program prints.
        let rung = Arc::new(AtomicBool::new(false));
        let (bell, flag) = (tx.clone(), rung.clone());
        pane.pty().on_output(move || {
            if !flag.swap(true, Ordering::AcqRel) {
                let _ = bell.send(Msg::Output);
            }
        });
        std::thread::Builder::new()
            .name("crew-pane".into())
            .spawn(move || run(pane, rx, &rung))?;
        Ok(Self(tx))
    }

    /// A new client; `None` once the pane is closed. `gone` runs once,
    /// when the client's place ends (or was never given): one stuck in a
    /// write is not in [`next`](Self::next) to hear that the pane closed.
    pub fn attach(&self, gone: impl FnOnce() + Send + 'static) -> Option<Attached> {
        self.ask(|to| Msg::Attach(Hangup(Some(Box::new(gone))), to))
    }

    /// Wait until the pane has something for `id`, and take it all. `None`
    /// when there will be nothing more: `id` detached, or the pane closed.
    /// The program ending is not that; it is a [`PaneEvent::Exited`].
    pub fn next(&self, id: ClientId) -> Option<Vec<PaneEvent>> {
        self.ask(|to| Msg::Next(id, to))
    }

    pub fn detach(&self, id: ClientId) {
        let _ = self.0.send(Msg::Detach(id));
    }

    pub fn resize(&self, size: GridSize) {
        let _ = self.0.send(Msg::Resize(size));
    }

    /// End the pane and its program.
    pub fn close(&self) {
        let _ = self.0.send(Msg::Close);
    }

    fn ask<T>(&self, msg: impl FnOnce(Sender<T>) -> Msg) -> Option<T> {
        let (tx, rx) = channel();
        self.0.send(msg(tx)).ok()?;
        rx.recv().ok()
    }

    /// Run `f` on the pane, on its thread.
    #[cfg(all(test, unix))]
    pub(crate) fn look<T: Send + 'static>(
        &self,
        f: impl FnOnce(&HostedPane) -> T + Send + 'static,
    ) -> T {
        self.ask(|to| {
            Msg::Look(Box::new(move |p| {
                let _ = to.send(f(p));
            }))
        })
        .expect("the pane is open")
    }
}

/// The pane's whole life. One message, one read budget and one round of
/// answers per turn, so neither a flood nor a busy client holds up the rest.
fn run(mut pane: HostedPane, rx: Receiver<Msg>, rung: &AtomicBool) {
    let mut waiting: Vec<(ClientId, Sender<Vec<PaneEvent>>)> = Vec::new();
    let mut clients: Vec<(ClientId, Hangup)> = Vec::new();
    let mut settle: Option<Instant> = None;
    loop {
        let msg = match settle {
            _ if pane.pty().has_pending() => rx.try_recv().ok(),
            Some(at) => rx
                .recv_timeout(at.saturating_duration_since(Instant::now()))
                .ok(),
            // Never an error: the reader's bell holds a sender.
            None => rx.recv().ok(),
        };
        match msg {
            None | Some(Msg::Output) => {}
            Some(Msg::Attach(gone, to)) => {
                let (id, input) = (pane.attach(), pane.pty().writer());
                match to.send(Attached { id, input }) {
                    Ok(()) => clients.push((id, gone)),
                    Err(_) => pane.detach(id),
                }
            }
            Some(Msg::Next(id, to)) => waiting.push((id, to)),
            Some(Msg::Detach(id)) => {
                pane.detach(id);
                clients.retain(|(c, _)| *c != id);
            }
            Some(Msg::Resize(size)) => pane.resize(size),
            Some(Msg::Close) => return,
            #[cfg(all(test, unix))]
            Some(Msg::Look(f)) => f(&pane),
        }
        // Cleared before the read: a chunk queued after it rings again.
        rung.swap(false, Ordering::AcqRel);
        let read = pane.pump();
        // A deadline, not a wait: whoever asks for something meanwhile must
        // not call it off.
        let now = Instant::now();
        settle = match read {
            0 => settle.filter(|at| *at > now),
            _ => Some(now + SETTLE),
        };
        waiting.retain(|(id, to)| match pane.owes(*id) {
            Some(false) => true,
            Some(true) => {
                let _ = to.send(pane.take(*id).unwrap_or_default());
                false
            }
            // Dropping `to` tells the client it has left.
            None => false,
        });
    }
}

#[cfg(all(test, unix))]
#[path = "panethread_tests.rs"]
pub(crate) mod tests;
