//! OSC 7577 resume records on a live pane (child module of `pty`; the check
//! is [`crate::osc7577`], the owner rules [`crate::ptyowner`]). Kept apart
//! from the OSC 7501 status set on purpose: RIS, DECSTR, alt-screen and
//! OSC 133 must not clear them, since none of those is token-protected.
//!
//! A record lives as long as its owner, plus [`LINGER`]: one whose program
//! exited just before crew quit still counts. Closing the pane drops them
//! all with the `PtyTerm`.
use std::time::{Duration, Instant};

use super::PtyTerm;
use crate::osc7577::{check, ResumeRecord, Verdict};
use crate::ptylaunch::OwnerLaunch;
use crate::ptyowner::{alive, vet, OsProcs, Procs};

/// Records per pane. A 17th live owner is not stored, so a flood of reports
/// cannot push out the ones already held.
const MAX_RECORDS: usize = 16;
/// Pids whose last accepted time is remembered (the replay guard).
const MAX_TIMES: usize = 64;
/// How long a record outlives its owner.
pub(crate) const LINGER: Duration = Duration::from_secs(2);

/// One record and what identifies its owner.
struct Held {
    rec: ResumeRecord,
    /// The owner's start time, so a reused pid is a different owner.
    start: u64,
    /// When the owner was first seen gone.
    gone: Option<Instant>,
    /// How the owner was started, read when its first record came in.
    launch: Option<OwnerLaunch>,
}

/// A pane's resume records, and the replay guard that outlives a `clear`.
#[derive(Default)]
pub(crate) struct ResumeSet {
    held: Vec<Held>,
    /// `(pid, time)` of the last accepted report, oldest first.
    times: Vec<(u32, u64)>,
}

impl ResumeSet {
    pub(crate) fn last(&self, pid: u32) -> Option<u64> {
        self.times.iter().find(|(p, _)| *p == pid).map(|(_, t)| *t)
    }

    fn stamp(&mut self, pid: u32, time: u64) {
        self.times.retain(|(p, _)| *p != pid);
        if self.times.len() >= MAX_TIMES {
            self.times.remove(0);
        }
        self.times.push((pid, time));
    }

    /// Apply one checked report. `root` is the pane's first process: a
    /// record's owner must be it or below it ([`vet`]).
    pub(crate) fn apply(&mut self, verdict: Verdict, procs: &mut impl Procs, root: u32) {
        match verdict {
            Verdict::Ignore | Verdict::Reject { owner: None, .. } => {}
            Verdict::Reject {
                owner: Some(pid),
                time,
            }
            | Verdict::Clear { pid, time } => {
                self.stamp(pid, time);
                self.held.retain(|h| h.rec.pid != pid);
            }
            Verdict::Set(rec) => self.set(rec, procs, root),
        }
    }

    /// Store `rec`. An owner that fails the check is ignored, as a bad
    /// `mac` is: nothing changes and its time is not stamped. One already
    /// holding a record stays trusted while it is the same process, even
    /// if its parent exited and it was moved under pid 1.
    fn set(&mut self, rec: ResumeRecord, procs: &mut impl Procs, root: u32) {
        let had = self.held.iter().find(|h| h.rec.pid == rec.pid);
        let known = had
            .filter(|h| alive(procs, rec.pid, h.start))
            .map(|h| (h.start, h.launch.clone()));
        let fresh = || vet(procs, rec.pid, root).map(|s| (s, procs.launch(rec.pid, root)));
        let Some((start, launch)) = known.or_else(fresh) else {
            return;
        };
        if had.is_none() && self.held.len() >= MAX_RECORDS {
            // Dead owners make room before the cap says no.
            self.held.retain(|h| alive(procs, h.rec.pid, h.start));
            if self.held.len() >= MAX_RECORDS {
                return;
            }
        }
        self.stamp(rec.pid, rec.time);
        self.held.retain(|h| h.rec.pid != rec.pid);
        self.held.push(Held {
            rec,
            start,
            gone: None,
            launch,
        });
    }

    /// Drop each record whose owner has been gone for [`LINGER`].
    pub(crate) fn sweep(&mut self, procs: &mut impl Procs, now: Instant) {
        for h in &mut self.held {
            if alive(procs, h.rec.pid, h.start) {
                h.gone = None;
            } else {
                h.gone.get_or_insert(now);
            }
        }
        self.held
            .retain(|h| h.gone.is_none_or(|g| now.duration_since(g) < LINGER));
    }

    pub(crate) fn records(&self) -> Vec<&ResumeRecord> {
        self.held.iter().map(|h| &h.rec).collect()
    }

    pub(crate) fn launch(&self, pid: u32) -> Option<&OwnerLaunch> {
        let h = self.held.iter().find(|h| h.rec.pid == pid)?;
        h.launch.as_ref()
    }

    /// When `pid`'s owner started (seconds since the epoch, as the OS
    /// counts it). A process starts after every one of its ancestors.
    pub(crate) fn start(&self, pid: u32) -> Option<u64> {
        self.held.iter().find(|h| h.rec.pid == pid).map(|h| h.start)
    }

    /// Whether `pid`'s owner was seen gone (its record is lingering).
    pub(crate) fn exited(&self, pid: u32) -> bool {
        self.held
            .iter()
            .any(|h| h.rec.pid == pid && h.gone.is_some())
    }
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl PtyTerm {
    /// What this pane's programs asked to be resumed as (OSC 7577), each
    /// signed with the pane's token, oldest first. Requests only: trust
    /// rules decide.
    pub fn resume_records(&self) -> Vec<&ResumeRecord> {
        self.resume.records()
    }

    /// Whether the owner of `pid`'s record has exited (the record goes
    /// [`LINGER`] after crew first saw that).
    pub fn resume_exited(&self, pid: u32) -> bool {
        self.resume.exited(pid)
    }

    /// How the owner of `pid`'s record was started, as the OS said when
    /// its record came in; `None` when the OS would not say.
    pub fn resume_launch(&self, pid: u32) -> Option<&OwnerLaunch> {
        self.resume.launch(pid)
    }

    /// When the owner of `pid`'s record started. A process starts no
    /// earlier than its parent, so of two owners in one pane the one that
    /// started first is never the other's descendant.
    pub fn resume_start(&self, pid: u32) -> Option<u64> {
        self.resume.start(pid)
    }

    /// Look at each record's owner and drop those gone for [`LINGER`].
    /// crew calls this about once a second, whether or not the pane prints.
    pub fn sweep_resume(&mut self) {
        if !self.resume.held.is_empty() {
            self.resume.sweep(&mut OsProcs, Instant::now());
        }
    }

    /// Check the reports the sniffer queued. With no token (the RNG failed)
    /// nothing can be signed, so they are dropped unread; under root resume
    /// is off, and with no first process there is no tree to check against.
    pub(super) fn take_resume_reports(&mut self) {
        if !self.core.has_resume_bodies() {
            return;
        }
        let bodies = self.core.take_resume_bodies();
        self.check_resume(bodies);
    }

    /// Check `bodies` and keep what passes, as [`Self::take_resume_reports`]
    /// does for the sniffer's and `accept_report` for the socket's.
    pub(super) fn check_resume(&mut self, bodies: Vec<Vec<u8>>) {
        let Some(token) = &self.token else { return };
        let Some(root) = self.child.process_id() else {
            return;
        };
        if crate::ptyowner::elevated() {
            return;
        }
        let now = now();
        for body in bodies {
            let v = check(
                &body,
                token.expose(),
                now,
                |p| self.resume.last(p),
                cfg!(windows),
            );
            self.resume.apply(v, &mut OsProcs, root);
        }
    }
}

#[cfg(test)]
#[path = "ptyresume_tests.rs"]
mod tests;
