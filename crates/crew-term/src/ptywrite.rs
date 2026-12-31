//! A pane's input, written from its own thread.
//!
//! Writing to a pty blocks while the program on the other end isn't
//! reading: a raw-mode program that is busy or stuck (a hung TUI, ssh over
//! a stalled link) takes nothing, and the kernel's buffer is about a
//! kilobyte. Every key, paste and query reply was written on the window's
//! thread, so a Cmd+V into such a program froze every pane and the whole UI
//! until the program read or died (measured 2026-11-02: a 4 KiB write sat
//! 3.8 s on a `stty raw; sleep 4` child, then failed). Now each pane's
//! writes go into a queue a thread of its own drains, in order. A write
//! returns at once; once a write to the program has failed (it is gone),
//! the next one reports a broken pipe.
use std::io::{Error, ErrorKind, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;

use crate::{hostable, write_input, GridSize, PaneInput};

/// The sending end of a pane's input queue. Clones share the queue, so
/// keys, pastes and replies reach the program in the order they were sent.
/// The count is the bytes sent but not yet taken by the program. The flag:
/// the program is hosted elsewhere, and what goes to it goes in frames.
#[derive(Clone)]
pub(super) struct Input(Sender<Vec<u8>>, Arc<AtomicUsize>, bool);

/// Start the thread that owns the pty's writer.
pub(super) fn start(mut writer: Box<dyn Write + Send>) -> Input {
    let (tx, rx) = channel::<Vec<u8>>();
    let backlog = Arc::new(AtomicUsize::new(0));
    let left = backlog.clone();
    std::thread::spawn(move || {
        for bytes in rx {
            let ok = writer.write_all(&bytes).and_then(|_| writer.flush());
            left.fetch_sub(bytes.len(), Ordering::Relaxed);
            if ok.is_err() {
                break;
            }
        }
    });
    Input(tx, backlog, false)
}

/// The same for a hosted program: `writer` is its attach stream, and takes
/// whole frames only (`crate::paneframe`).
#[cfg(unix)]
pub(super) fn start_framed(writer: Box<dyn Write + Send>) -> Input {
    let Input(tx, backlog, _) = start(writer);
    Input(tx, backlog, true)
}

impl Input {
    pub(super) fn framed(&self) -> bool {
        self.2
    }

    /// Ask the server for a new size, behind what was typed before it. A size
    /// it would refuse is not asked for: it hangs up on a bad frame.
    pub(super) fn resize(&self, size: GridSize) {
        let mut frame = Vec::new();
        if hostable(size) && write_input(&mut frame, &PaneInput::Resize(size)).is_ok() {
            let _ = self.queue(frame);
        }
    }

    fn queue(&self, bytes: Vec<u8>) -> std::io::Result<()> {
        let n = bytes.len();
        // Counted before the send, so the thread's decrement can't run first.
        self.1.fetch_add(n, Ordering::Relaxed);
        self.0.send(bytes).map_err(|_| {
            self.1.fetch_sub(n, Ordering::Relaxed);
            Error::new(ErrorKind::BrokenPipe, "the pane's program is gone")
        })
    }
}

impl super::PtyTerm {
    /// Bytes written to this pane's program that it has not taken yet. A
    /// program that stops reading leaves them queued in crew's memory, so a
    /// caller about to send a large reply (an OSC 52 clipboard read) waits
    /// for this to drain rather than stack another copy behind it.
    pub fn input_backlog(&self) -> usize {
        self.input.1.load(Ordering::Relaxed)
    }
}

impl Write for Input {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let bytes = match self.framed() {
            false => buf.to_vec(),
            true => {
                let mut frames = Vec::with_capacity(buf.len() + 5);
                write_input(&mut frames, &PaneInput::Keys(buf.to_vec()))?;
                frames
            }
        };
        self.queue(bytes).map(|_| buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
#[path = "ptywrite_tests.rs"]
mod tests;
