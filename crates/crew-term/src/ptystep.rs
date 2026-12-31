//! What one step of a pane's stream does to its terminal (child module of
//! `pty`): the same for a program of this process, whose reader thread only
//! ever queues output, and for one hosted elsewhere (`ptyremote`).
use super::*;

impl PtyTerm {
    /// Take one step; what it counts against the read budget.
    pub(super) fn step(&mut self, ev: PaneEvent) -> usize {
        match ev {
            PaneEvent::Output(bytes) => {
                self.output(&bytes);
                bytes.len()
            }
            // Not `output`: what a pane already shows is no news to whoever
            // watches for a word or waits for an answer.
            PaneEvent::Snapshot { size, snap } => {
                self.core.restart(size, &snap.bytes);
                snap.bytes.len()
            }
            PaneEvent::Resized(size) => {
                self.core.resize(size);
                1
            }
            PaneEvent::Exited => {
                self.ended();
                1
            }
        }
    }

    /// The program is gone and all it printed has been read.
    pub(super) fn ended(&mut self) {
        self.exited = true;
        self.core.status_mut().forget_live();
    }

    fn output(&mut self, chunk: &[u8]) {
        self.core.feed(chunk);
        // Per chunk, so a burst cannot outrun the sniffer's queue.
        self.take_resume_reports();
        self.tap.feed(chunk);
        if !self.watch.is_empty() {
            for hit in scan(&mut self.scan_tail, chunk, &self.watch) {
                if !self.hits.contains(&hit) {
                    self.hits.push(hit);
                }
            }
        }
    }
}
