//! A terminal whose program lives in another process: the app's end of an
//! attach stream (`docs/plan/pane-server.md`, step 4; child module of `pty`).
//!
//! It is a [`PtyTerm`] like any other to whoever draws it or types into it.
//! What differs:
//! - The server's core answers the program's queries. This one parses the
//!   same bytes and would answer them again, so its answers are dropped.
//! - A resize is asked for, and happens where the stream says it did.
//! - Dropping it leaves the program running. That is the point.
//! - What only the pty or the child can tell (the foreground program, a
//!   password being read, an exit status) is not known here yet.
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::mpsc::SyncSender;

use portable_pty::{Child, ChildKiller, ExitStatus, MasterPty, PtySize};

use super::*;
use crate::read_event;

/// Output is queued in pieces the size a local pty's reader takes, so
/// [`CHANNEL_CAP`] bounds both alike and past it the debt stays with the
/// server, which caps it and catches this end up with a snapshot.
const PIECE: usize = 8192;

impl PtyTerm {
    /// Show the hosted pane that `stream` is attached to. `from` is the
    /// stream's reading end: whoever read the line that granted it may hold
    /// bytes that came after. `pid` is the pane's first process. The size is
    /// `size` until the stream's first snapshot arrives.
    pub fn remote(
        from: impl Read + Send + 'static,
        stream: UnixStream,
        size: GridSize,
        pid: Option<u32>,
    ) -> Result<Self> {
        // A program with nothing to say is not a dead one.
        stream.set_read_timeout(None)?;
        let input = ptywrite::start_framed(Box::new(stream.try_clone()?));
        let (tx, rx) = sync_channel(CHANNEL_CAP);
        let wake = ptywake::Wake::default();
        let bell = wake.clone();
        std::thread::Builder::new()
            .name("crew-pane-view".into())
            .spawn(move || {
                forward(from, &tx, &bell);
                // Dropped first: the drain this rings for must see the end.
                drop(tx);
                bell.ring();
            })?;
        let (master, child) = (Box::new(Line(stream)), Box::new(Elsewhere(pid)));
        // No resume token: the server made it and does the checking.
        Ok(Self::over(size, master, child, input, rx, wake, None))
    }
}

/// Queue what the stream brings until it ends, breaks, or nobody listens.
fn forward(mut from: impl Read, tx: &SyncSender<PaneEvent>, bell: &ptywake::Wake) {
    while let Ok(Some(ev)) = read_event(&mut from) {
        let sent = match &ev {
            PaneEvent::Output(b) if b.len() > PIECE => b
                .chunks(PIECE)
                .try_for_each(|c| tx.send(PaneEvent::Output(c.into()))),
            _ => tx.send(ev),
        };
        if sent.is_err() {
            return;
        }
        bell.ring();
    }
}

/// Stands where a local pane has its pty.
struct Line(UnixStream);

impl Drop for Line {
    /// Ends the reader. Only the reading side: the input thread still sends
    /// what was typed last, and its end closes the stream.
    fn drop(&mut self) {
        let _ = self.0.shutdown(Shutdown::Read);
    }
}

fn not_here() -> Error {
    Error::new(ErrorKind::Unsupported, "the program is hosted elsewhere")
}

impl MasterPty for Line {
    /// Nothing: a resize goes through the input queue (`resize_pty`), or it
    /// could land in the middle of a frame of keys.
    fn resize(&self, _: PtySize) -> anyhow::Result<()> {
        Ok(())
    }
    fn get_size(&self) -> anyhow::Result<PtySize> {
        Err(not_here().into())
    }
    fn try_clone_reader(&self) -> anyhow::Result<Box<dyn Read + Send>> {
        Err(not_here().into())
    }
    fn take_writer(&self) -> anyhow::Result<Box<dyn Write + Send>> {
        Err(not_here().into())
    }
    fn process_group_leader(&self) -> Option<libc::pid_t> {
        None
    }
    fn as_raw_fd(&self) -> Option<std::os::fd::RawFd> {
        None
    }
    fn tty_name(&self) -> Option<std::path::PathBuf> {
        None
    }
}

/// Stands where a local pane has its child, with the pid it has over there.
#[derive(Debug, Clone)]
struct Elsewhere(Option<u32>);

impl ChildKiller for Elsewhere {
    /// Nothing: a view that goes away does not end what it looked at.
    fn kill(&mut self) -> Result<()> {
        Ok(())
    }
    fn clone_killer(&self) -> Box<dyn ChildKiller + Send + Sync> {
        Box::new(self.clone())
    }
}

impl Child for Elsewhere {
    /// An error, not "still running", which would be polled for.
    fn try_wait(&mut self) -> Result<Option<ExitStatus>> {
        Err(not_here())
    }
    fn wait(&mut self) -> Result<ExitStatus> {
        Err(not_here())
    }
    fn process_id(&self) -> Option<u32> {
        self.0
    }
}

#[cfg(test)]
#[path = "ptyremote_tests.rs"]
mod tests;
