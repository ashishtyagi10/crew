//! How a resume record's owner was started (resume plan A5).
//!
//! Trust rules rebuild the command that resumes a program from the flags
//! it was started with, not from what it reports, so crew reads the
//! owner's command line from the OS. It is read once, when a record from a
//! new owner is accepted: a record outlives its owner by a couple of
//! seconds, and by then there is no process left to ask.
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

/// What the OS says about a record's owner.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwnerLaunch {
    /// The command line it was started with, each argument whole.
    pub argv: Vec<String>,
    /// The process's own name (`claude`).
    pub name: String,
    /// Its executable, as the OS reports it.
    pub exe: Option<String>,
    /// The folder it ran in.
    pub cwd: Option<String>,
    /// Its parent's name: a shell, or a wrapper such as a sandbox.
    pub parent: Option<String>,
    /// It is the pane's first process, which crew started itself.
    pub first: bool,
}

/// [`OwnerLaunch`] of `pid` read from the OS, `None` when the process or
/// its command line cannot be read.
pub(crate) fn read(pid: u32, root: u32) -> Option<OwnerLaunch> {
    let id = Pid::from_u32(pid);
    let mut sys = System::new();
    let what = ProcessRefreshKind::nothing()
        .with_cmd(UpdateKind::Always)
        .with_exe(UpdateKind::Always)
        .with_cwd(UpdateKind::Always);
    sys.refresh_processes_specifics(ProcessesToUpdate::Some(&[id]), true, what);
    let p = sys.process(id)?;
    let text = |s: &std::ffi::OsStr| s.to_string_lossy().into_owned();
    let argv: Vec<String> = p.cmd().iter().map(|a| text(a)).collect();
    if argv.is_empty() {
        return None;
    }
    let mut launch = OwnerLaunch {
        argv,
        name: text(p.name()),
        exe: p.exe().map(|e| e.to_string_lossy().into_owned()),
        cwd: p.cwd().map(|c| c.to_string_lossy().into_owned()),
        parent: None,
        first: pid == root,
    };
    if let Some(up) = p.parent() {
        let names = ProcessRefreshKind::nothing();
        sys.refresh_processes_specifics(ProcessesToUpdate::Some(&[up]), true, names);
        launch.parent = sys.process(up).map(|q| text(q.name()));
    }
    Some(launch)
}
