use portable_pty::{native_pty_system, CommandBuilder, PtySize};
use std::path::Path;
use std::sync::mpsc::{sync_channel, Receiver};

use crate::model::{GridSize, RenderCell, TermCore, TermModel};

/// Chunks buffered from the reader thread: at 8 KiB each, ~8 MiB. Past it a
/// runaway program's `write` blocks, throttled to our drain rate instead of
/// piling up unbounded memory and parse work.
const CHANNEL_CAP: usize = 1024;

/// Maximum bytes drained from the PTY into the parser per `try_read` — i.e. per
/// poll tick. Without this cap a program that floods output (`yes`, `cat` of a
/// huge file, a noisy build) makes a single `try_read` parse the entire backlog
/// on the main thread, freezing rendering and input in EVERY pane until it
/// finishes; the remainder is consumed on following ticks (see `has_pending`).
const READ_BUDGET: usize = 256 * 1024;

pub struct PtyTerm {
    pub(crate) core: TermCore,
    master: Box<dyn portable_pty::MasterPty + Send>,
    /// The single pty writer, shared between the app's input path (see
    /// [`PtyTerm::writer`]) and `try_read`'s query replies (OSC color / DSR
    /// answers) — portable-pty only hands out one writer per master.
    input: ptywrite::Input,
    rx: Receiver<Vec<u8>>,
    exited: bool,
    /// `try_read` stopped at `READ_BUDGET` with bytes still queued.
    pending: bool,
    /// Case-insensitive substrings watched in the output stream (lowercased).
    /// Empty disables scanning entirely (zero overhead).
    watch: Vec<String>,
    /// Trailing partial line carried between `try_read`s so a watched pattern
    /// split across reads still matches.
    scan_tail: String,
    /// Watched patterns matched since the last `take_matches`.
    hits: Vec<String>,
    /// Inter-pane `ask` output tap: `Some(buf)` while an ask targets this
    /// pane — `try_read` appends each raw output chunk (lossy UTF-8) so the
    /// asker's liveness engine can scan for its answer sentinel. `None` = off
    /// (zero overhead). See crew-app `askwait`.
    capture: Option<String>,
    child: Box<dyn portable_pty::Child + Send + Sync>,
    /// The focus state last reported under DECSET 1004 (see `focusreport`).
    focus_told: Option<bool>,
    /// The last foreground answer, kept when the OS can't say (`fgpid`).
    fg_last: std::cell::Cell<Option<u32>>,
    /// This pane's `OSC7577_TOKEN` (`ptytoken`); `None` if the RNG failed.
    pub(crate) token: Option<crate::ptytoken::Token>,
    /// OSC 7577 resume records (`ptyresume`).
    resume: ptyresume::ResumeSet,
}

impl PtyTerm {
    /// Keep `lines` of scrollback (crew-app's `scrollback` setting).
    pub fn set_scrollback(&mut self, lines: usize) {
        self.core.set_scrollback(lines);
    }

    /// True once the child exited and all its output was drained (`try_read`).
    pub fn exited(&self) -> bool {
        self.exited
    }

    /// Returns a fresh writer to the master PTY end (sends input to the shell).
    /// Handles share one underlying writer, so this can be called repeatedly.
    pub fn writer(&self) -> Box<dyn std::io::Write + Send> {
        Box::new(self.input.clone())
    }

    /// Whether the program enabled DECSET 2031 — it wants a
    /// [`crate::scheme_report`] pushed when the light/dark scheme changes.
    pub fn scheme_notify_enabled(&self) -> bool {
        self.core.scheme_notify_enabled()
    }

    /// Drains pending bytes from the reader thread into the terminal model,
    /// returning the number of bytes consumed this tick. At most `READ_BUDGET`
    /// bytes are drained per call so one flooding pane can't stall the event
    /// loop; when bytes remain queued past the budget, `has_pending` returns true
    /// and the rest is consumed on the next tick.
    pub fn try_read(&mut self) -> usize {
        use std::sync::mpsc::TryRecvError;
        let mut total = 0;
        self.pending = false;
        loop {
            // Stop once this tick's budget is spent. The reader thread can refill
            // the channel as fast as we drain it (a flooding child), so without
            // this cap the loop never sees `Empty` and parses forever, hanging
            // the event loop. Leftover bytes are flagged via `pending`.
            if total >= READ_BUDGET {
                self.pending = true;
                break;
            }
            match self.rx.try_recv() {
                Ok(chunk) => {
                    total += chunk.len();
                    self.core.feed(&chunk);
                    // Per chunk, so a burst cannot outrun the sniffer's queue.
                    self.take_resume_reports();
                    if let Some(buf) = &mut self.capture {
                        buf.push_str(&String::from_utf8_lossy(&chunk));
                    }
                    if !self.watch.is_empty() {
                        for hit in scan(&mut self.scan_tail, &chunk, &self.watch) {
                            if !self.hits.contains(&hit) {
                                self.hits.push(hit);
                            }
                        }
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    // Reader thread ended → child exited and output is drained.
                    self.exited = true;
                    self.core.status_mut().forget_live();
                    break;
                }
            }
        }
        total = total.max(usize::from(self.core.flush_stale_sync()));
        // Queries parsed above (OSC color probes, DSR) owe the child an
        // answer on its input; unanswered probes make agent CLIs assume a
        // dark background and mis-pick their output palette.
        if let Some(reply) = self.core.take_replies() {
            let _ = std::io::Write::write_all(&mut self.input, reply.as_bytes());
        }
        total
    }

    /// True when the last `try_read` left bytes queued (it hit `READ_BUDGET`),
    /// so the poll loop keeps draining rather than waiting a full tick.
    pub fn has_pending(&self) -> bool {
        self.pending
    }

    /// Begin taking a copy of this pane's raw output for an inter-pane `ask`
    /// (see `take_capture`). Idempotent; keeps any already-captured bytes.
    pub fn start_capture(&mut self) {
        self.capture.get_or_insert_with(String::new);
    }

    /// Stop copying output (the ask resolved). Discards the buffer.
    pub fn stop_capture(&mut self) {
        self.capture = None;
    }

    /// Drain the output captured since the last call (empty when not
    /// capturing), leaving capture on so the next tick's delta accrues.
    pub fn take_capture(&mut self) -> String {
        self.capture
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    /// Set the case-insensitive substrings watched in this pane's output. Blank
    /// entries are dropped; an empty list disables scanning. Lowercased here so
    /// matching in `scan` is a plain `contains`.
    pub fn set_watch_patterns(&mut self, patterns: &[String]) {
        self.watch = patterns
            .iter()
            .filter(|p| !p.is_empty())
            .map(|p| p.to_lowercase())
            .collect();
    }

    /// Take the watched patterns matched since the last call (clearing them).
    pub fn take_matches(&mut self) -> Vec<String> {
        std::mem::take(&mut self.hits)
    }
}

/// Max bytes of partial (newline-free) output carried between [`scan`] calls, so
/// a pattern split across reads still matches without letting a newline-free
/// flood (e.g. a progress bar redrawing with `\r`) grow the carry unbounded.
const SCAN_CARRY_CAP: usize = 4096;

#[path = "fgpid.rs"]
mod fgpid;
#[path = "focusreport.rs"]
mod focusreport;
#[path = "promptmodes.rs"]
mod promptmodes;
#[path = "ptyforeground.rs"]
pub(crate) mod ptyforeground;
#[path = "ptyimage.rs"]
mod ptyimage;
#[path = "ptyreport.rs"]
mod ptyreport;
#[path = "ptyresume.rs"]
mod ptyresume;
#[path = "ptyrun.rs"]
mod ptyrun;
#[path = "ptyscan.rs"]
mod ptyscan;
#[path = "ptyspawn.rs"]
mod ptyspawn;
#[path = "ptystatus.rs"]
mod ptystatus;
#[path = "ptyview.rs"]
mod ptyview;
#[path = "ptywrite.rs"]
mod ptywrite;
use ptyscan::scan;
#[cfg(test)]
use ptyscan::strip_ansi;

#[cfg(test)]
#[path = "pty_tests.rs"]
mod pty_tests;
#[cfg(all(test, unix))]
#[path = "ptysize_tests.rs"]
mod ptysize_tests;
