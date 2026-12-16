//! The pane's foreground program as a would-be resume owner (resume plan
//! A7): a program that never reports OSC 7577 can still be resumed when
//! crew finds its session some other way (Claude Code's own session
//! file), and then it must pass the same owner checks and trust rules as a
//! program that reported.
use super::PtyTerm;
use crate::ptylaunch::OwnerLaunch;
use crate::ptyowner::{alive, elevated, vet, OsProcs, Procs};

/// The pane's foreground process, vetted as an owner would be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForegroundOwner {
    pub pid: u32,
    /// When it started, in seconds since the epoch.
    pub start: u64,
    /// How it was started, read from the OS.
    pub launch: OwnerLaunch,
}

/// [`ForegroundOwner`] for `pid` in the pane whose first process is
/// `root`: alive, crew's user, `root` or below it, and its command line
/// readable. Never under a root crew, as with reports.
pub(crate) fn owner_of(procs: &mut impl Procs, pid: u32, root: u32) -> Option<ForegroundOwner> {
    if elevated() {
        return None;
    }
    let start = vet(procs, pid, root)?;
    let launch = procs.launch(pid, root)?;
    Some(ForegroundOwner { pid, start, launch })
}

impl PtyTerm {
    /// The program in the foreground of this pane, vetted as a resume
    /// owner; `None` at the prompt, or when it fails the checks.
    pub fn foreground_owner(&self) -> Option<ForegroundOwner> {
        let pid = self.foreground_pid()?;
        let root = self.child.process_id()?;
        owner_of(&mut OsProcs, pid, root)
    }
}

/// Whether `pid` is still the process that started at `start`: one OS
/// lookup, so a program already vetted need not be vetted again.
pub fn same_process(pid: u32, start: u64) -> bool {
    alive(&mut OsProcs, pid, start)
}

#[cfg(test)]
#[path = "ptyforeground_tests.rs"]
mod tests;
