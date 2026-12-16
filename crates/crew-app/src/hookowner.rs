//! Who owns an agent's session, for `crew hook` (resume plan B3, B4): the
//! nearest process named for the agent (`claude`, `codex`) above the hook. The hook's own parent is
//! `sh`, running crew's `… || true`; that shell exits with the hook, so it
//! must never be the owner. Checked on macOS with Claude Code only; the
//! codex name is the native binary's, unverified on a running Codex.

use crate::hookagent::Agent;

/// The nearest `agent` process above this one, read from the OS one pid at
/// a time; `None` when there is none (an npm claude shows as `node`).
pub(crate) fn nearest(agent: Agent) -> Option<u32> {
    owner_above(parent_pid()?, agent, |pid| {
        use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
        let id = Pid::from_u32(pid);
        let mut sys = System::new();
        sys.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[id]),
            true,
            ProcessRefreshKind::nothing(),
        );
        let p = sys.process(id)?;
        let name = p.name().to_string_lossy().into_owned();
        Some((name, p.parent().map(Pid::as_u32)))
    })
}

#[cfg(unix)]
fn parent_pid() -> Option<u32> {
    Some(std::os::unix::process::parent_id())
}

#[cfg(not(unix))]
fn parent_pid() -> Option<u32> {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
    let me = Pid::from_u32(std::process::id());
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[me]),
        true,
        ProcessRefreshKind::nothing(),
    );
    sys.process(me)?.parent().map(Pid::as_u32)
}

/// How far up [`owner_above`] looks: the hook's `sh`, then Claude Code.
const MAX_HOPS: usize = 8;

/// From `start` up, the first process named for `agent` (`claude`,
/// `claude.exe`); `look` gives a pid's name and parent.
pub(crate) fn owner_above(
    start: u32,
    agent: Agent,
    mut look: impl FnMut(u32) -> Option<(String, Option<u32>)>,
) -> Option<u32> {
    let mut pid = start;
    for _ in 0..MAX_HOPS {
        if pid <= 1 {
            return None;
        }
        let (name, parent) = look(pid)?;
        if agent.owns(&name) {
            return Some(pid);
        }
        pid = parent?;
    }
    None
}

#[cfg(test)]
#[path = "hookowner_tests.rs"]
mod tests;
