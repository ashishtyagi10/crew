//! A pane that outlives whoever is looking at it: the pane server's half of
//! `docs/plan/pane-server.md` that needs no socket. It owns the program and
//! the one core that answers its queries, and keeps a queue per client.
//!
//! A client is a core somewhere else, fed what [`HostedPane::take`] returns
//! in order. It starts from a [`PaneEvent::Snapshot`], and gets another
//! whenever it falls too far behind, so a stalled client costs at most
//! [`QUEUE_CAP`] and catches up to the screen as it is, not by replaying
//! everything it missed.
use std::collections::VecDeque;
use std::sync::Arc;

use crate::{GridSize, PtyTerm, Snapshot, TermModel, SNAPSHOT_CAP};

/// The most output kept for one client of one pane.
pub const QUEUE_CAP: usize = 8 << 20;

/// What an event costs beyond its bytes, so a program that prints one byte
/// at a time cannot grow a stalled queue past the cap in bookkeeping.
const EVENT_COST: usize = 64;

/// One step of a client's copy of the pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneEvent {
    /// Start over: a fresh core of `size`, fed these bytes.
    Snapshot { size: GridSize, snap: Snapshot },
    /// Bytes the program printed.
    Output(Arc<[u8]>),
    /// The pane changed size HERE in the stream: a client that resized any
    /// earlier or later would wrap its lines elsewhere.
    Resized(GridSize),
    /// The program ended and everything it printed has been sent.
    Exited,
}

impl PaneEvent {
    fn cost(&self) -> usize {
        EVENT_COST
            + match self {
                PaneEvent::Output(b) => b.len(),
                _ => 0,
            }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClientId(u64);

struct Client {
    id: ClientId,
    queue: VecDeque<PaneEvent>,
    cost: usize,
    /// The queue no longer leads to the present (just attached, or it
    /// overflowed): the next `take` starts from a snapshot.
    behind: bool,
    told_exit: bool,
}

impl Client {
    fn push(&mut self, ev: PaneEvent, cap: usize) {
        if self.behind {
            return;
        }
        self.cost += ev.cost();
        self.queue.push_back(ev);
        if self.cost > cap {
            self.restart();
        }
    }

    /// Drop what is queued. The snapshot is not taken here: a client that is
    /// not reading would be sent one for every cap's worth of output.
    fn restart(&mut self) {
        (self.queue, self.cost, self.behind) = (VecDeque::new(), 0, true);
    }
}

pub struct HostedPane {
    pty: PtyTerm,
    size: GridSize,
    clients: Vec<Client>,
    next: u64,
    cap: usize,
}

impl HostedPane {
    /// Host `pty`, spawned at `size` and not read from yet.
    pub fn new(mut pty: PtyTerm, size: GridSize) -> Self {
        pty.keep_output();
        Self {
            pty,
            size: size.floored(),
            clients: Vec::new(),
            next: 0,
            cap: QUEUE_CAP,
        }
    }

    /// Read what the program printed (one read budget, see
    /// [`PtyTerm::try_read`]), answer its queries, and queue the bytes for
    /// every client. Runs with no client attached too, or the program would
    /// block on a full pty.
    pub fn pump(&mut self) -> usize {
        let n = self.pty.try_read();
        let out = self.pty.take_output();
        if !out.is_empty() && !self.clients.is_empty() {
            self.tell(PaneEvent::Output(out.into()));
        }
        n
    }

    /// A new client. Its first [`take`](Self::take) is a snapshot.
    pub fn attach(&mut self) -> ClientId {
        let id = ClientId(self.next);
        self.next += 1;
        self.clients.push(Client {
            id,
            queue: VecDeque::new(),
            cost: 0,
            behind: true,
            told_exit: false,
        });
        id
    }

    /// Forget a client. The program does not notice.
    pub fn detach(&mut self, id: ClientId) {
        self.clients.retain(|c| c.id != id);
    }

    /// Everything `id` needs to be level with the pane as of the last
    /// `pump`; `None` for a client that is not attached.
    pub fn take(&mut self, id: ClientId) -> Option<Vec<PaneEvent>> {
        let c = self.clients.iter_mut().find(|c| c.id == id)?;
        let mut evs: Vec<PaneEvent> = std::mem::take(&mut c.queue).into();
        c.cost = 0;
        if std::mem::take(&mut c.behind) {
            evs.push(PaneEvent::Snapshot {
                size: self.size,
                snap: self.pty.snapshot(SNAPSHOT_CAP),
            });
        }
        if self.pty.exited() && !std::mem::replace(&mut c.told_exit, true) {
            evs.push(PaneEvent::Exited);
        }
        Some(evs)
    }

    /// Whether [`take`](Self::take) has something for `id`; `None` for a
    /// client that is not attached.
    pub fn owes(&self, id: ClientId) -> Option<bool> {
        let c = self.clients.iter().find(|c| c.id == id)?;
        Some(c.behind || !c.queue.is_empty() || (self.pty.exited() && !c.told_exit))
    }

    /// Resize the pane, and each client at this point of its stream.
    pub fn resize(&mut self, size: GridSize) {
        let size = size.floored();
        if size == self.size {
            return;
        }
        self.size = size;
        self.pty.resize(size);
        self.tell(PaneEvent::Resized(size));
    }

    /// A smaller queue, so a test can overrun it without megabytes.
    #[cfg(all(test, unix))]
    pub(crate) fn capped(mut self, cap: usize) -> Self {
        self.cap = cap;
        self
    }

    fn tell(&mut self, ev: PaneEvent) {
        for c in &mut self.clients {
            c.push(ev.clone(), self.cap);
        }
    }

    pub fn size(&self) -> GridSize {
        self.size
    }

    /// The hosted terminal, to read (its pid, its title, its screen).
    pub fn pty(&self) -> &PtyTerm {
        &self.pty
    }
}

#[cfg(all(test, unix))]
#[path = "ptyhost_tests.rs"]
mod tests;
