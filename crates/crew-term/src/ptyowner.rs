//! Who may own an OSC 7577 resume record (resume plan A4).
//!
//! The token proves a report came from inside the pane, but `pid` is only
//! what the report says. The owner must be alive, run as crew's own user,
//! and be the pane's first process or one of its descendants, so a program
//! that read the token cannot hang a record on a process in another tty.
//!
//! A process is known by its pid **and** its start time: a pid the OS has
//! handed to a new process is a different owner, whose old record is dead.
//! The checks sit behind [`Procs`] so the record set stays testable without
//! real processes; [`OsProcs`] asks the OS.
use crate::ptylaunch::OwnerLaunch;
use sysinfo::{Pid, ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, System, UpdateKind};

/// What a record's owner check needs to know about one process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Proc {
    pub parent: Option<u32>,
    /// The real user id; `None` where the OS has none (Windows).
    pub uid: Option<u32>,
    /// When it started, in the OS's units (seconds since the epoch).
    pub start: u64,
}

/// The process table, as the owner checks see it.
pub(crate) trait Procs {
    /// `pid` now; `None` once it has exited (a zombie has exited).
    fn get(&mut self, pid: u32) -> Option<Proc>;
    /// The user crew runs as.
    fn me(&mut self) -> Option<u32>;
    /// How `pid` was started, for the trust rules; `root` is the pane's
    /// first process.
    fn launch(&mut self, pid: u32, root: u32) -> Option<OwnerLaunch>;
}

/// How far up the parent chain an owner may be from the pane's first process.
const MAX_HOPS: usize = 64;

/// The owner's start time when `pid` may own a record in the pane whose
/// first process is `root`: alive, crew's user, and `root` or below it.
pub(crate) fn vet(procs: &mut impl Procs, pid: u32, root: u32) -> Option<u64> {
    let first = procs.get(pid)?;
    if (cfg!(unix) && first.uid.is_none()) || first.uid != procs.me() {
        return None;
    }
    let (mut at, mut cur) = (pid, first);
    for _ in 0..MAX_HOPS {
        if at == root {
            return Some(first.start);
        }
        at = cur.parent?;
        cur = procs.get(at)?;
    }
    None
}

/// Whether `pid` is still the process that started at `start`.
pub(crate) fn alive(procs: &mut impl Procs, pid: u32, start: u64) -> bool {
    procs.get(pid).is_some_and(|p| p.start == start)
}

/// Whether crew runs as root: resume is then off, as in Rex.
pub(crate) fn elevated() -> bool {
    #[cfg(unix)]
    // SAFETY: geteuid has no preconditions and cannot fail.
    return unsafe { libc::geteuid() } == 0;
    #[cfg(not(unix))]
    false
}

/// The OS's process table. Each lookup reads one pid afresh, so an entry
/// left from an earlier look can never stand in for a reused pid.
#[derive(Default)]
pub(crate) struct OsProcs;

impl Procs for OsProcs {
    fn get(&mut self, pid: u32) -> Option<Proc> {
        let id = Pid::from_u32(pid);
        let mut sys = System::new();
        sys.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[id]),
            true,
            ProcessRefreshKind::nothing().with_user(UpdateKind::Always),
        );
        let p = sys.process(id)?;
        if p.status() == ProcessStatus::Zombie {
            return None;
        }
        #[cfg(unix)]
        let uid = p.user_id().map(|u| **u);
        #[cfg(not(unix))]
        let uid = None;
        Some(Proc {
            parent: p.parent().map(Pid::as_u32),
            uid,
            start: p.start_time(),
        })
    }

    fn me(&mut self) -> Option<u32> {
        #[cfg(unix)]
        // SAFETY: getuid has no preconditions and cannot fail.
        return Some(unsafe { libc::getuid() });
        #[cfg(not(unix))]
        None
    }

    fn launch(&mut self, pid: u32, root: u32) -> Option<OwnerLaunch> {
        crate::ptylaunch::read(pid, root)
    }
}

/// A made-up process table for tests.
#[cfg(test)]
pub(crate) mod fake {
    use super::{OwnerLaunch, Proc, Procs};
    use std::collections::HashMap;

    /// crew's user in the fake table.
    pub(crate) const ME: u32 = 501;
    /// The pane's first process in the fake table.
    pub(crate) const ROOT: u32 = 1000;

    #[derive(Default)]
    pub(crate) struct Table(pub HashMap<u32, Proc>);

    impl Table {
        /// `ROOT`, and each of `pids` as its child, all crew's user, all
        /// started at 1.
        pub(crate) fn under_root(pids: impl IntoIterator<Item = u32>) -> Self {
            let mut t = Table::default();
            t.put(ROOT, None, ME, 1);
            for pid in pids {
                t.put(pid, Some(ROOT), ME, 1);
            }
            t
        }

        pub(crate) fn put(&mut self, pid: u32, parent: Option<u32>, uid: u32, start: u64) {
            let p = Proc {
                parent,
                uid: Some(uid),
                start,
            };
            self.0.insert(pid, p);
        }

        pub(crate) fn kill(&mut self, pid: u32) {
            self.0.remove(&pid);
        }
    }

    impl Procs for Table {
        fn get(&mut self, pid: u32) -> Option<Proc> {
            self.0.get(&pid).copied()
        }
        fn me(&mut self) -> Option<u32> {
            Some(ME)
        }
        /// Every live process was started as `prog-<pid>-<start>`.
        fn launch(&mut self, pid: u32, root: u32) -> Option<OwnerLaunch> {
            self.0.get(&pid).map(|p| OwnerLaunch {
                argv: vec![format!("prog-{pid}-{}", p.start)],
                first: pid == root,
                ..OwnerLaunch::default()
            })
        }
    }
}

#[cfg(test)]
#[path = "ptyowner_tests.rs"]
mod tests;
