//! Resume without a hook (resume plan A7): Claude Code's own record of
//! which session a running `claude` is in.
//!
//! Claude Code writes `<config>/sessions/<pid>.json` for each process it
//! runs, with `pid`, `sessionId`, `cwd` and `startedAt` (ms since the
//! epoch), and keeps each session's transcript as
//! `<config>/projects/<slug of cwd>/<sessionId>.jsonl`. So for a pane
//! whose foreground program is `claude`, crew can read its session from
//! the file named after that very pid, with no guessing between two
//! panes in one folder. This is Claude Code's internal layout, not an
//! interface, so it is off unless `resume.claude_files` is on, every
//! field is checked, and anything unexpected finds nothing. The command
//! it yields, `claude --resume <id>`, goes through the same trust rule as
//! a hook's report, with the process's own launch line.
use std::path::{Path, PathBuf};

use crew_term::ForegroundOwner;

/// The largest session file read; Claude Code's are well under 1 KiB.
const MAX_BYTES: u64 = 64 * 1024;

/// How much earlier than the OS's start time of the process the file's
/// `startedAt` may be, in seconds (the two clocks round differently).
/// Earlier still, the file is an older process's with the same (reused)
/// pid. Later is fine: Claude Code writes it once it is up.
const START_SLACK_S: u64 = 2;

/// A pane's foreground `claude` and the session it is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FileResume {
    pub owner: ForegroundOwner,
    /// The session id (a UUID).
    pub id: String,
    /// The folder the session belongs to.
    pub cwd: String,
}

impl FileResume {
    /// The command that resumes it, as a hook would have reported it.
    pub(crate) fn asked(&self) -> Vec<String> {
        vec!["claude".into(), "--resume".into(), self.id.clone()]
    }
}

/// Claude Code's folder: `$CLAUDE_CONFIG_DIR`, else `~/.claude`.
pub(crate) fn config_dir() -> Option<PathBuf> {
    match std::env::var_os("CLAUDE_CONFIG_DIR").filter(|d| !d.is_empty()) {
        Some(d) => Some(PathBuf::from(d)),
        None => dirs::home_dir().map(|h| h.join(".claude")),
    }
}

/// Claude Code's folder name for the project in `cwd`: every character
/// that is not an ASCII letter or digit becomes `-`
/// (`/Users/me/my.app` → `-Users-me-my-app`). Very long paths get a
/// different name there; their transcript is then not found, and the
/// pane is not resumed.
pub(crate) fn slug(cwd: &str) -> String {
    cwd.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// The session (id, folder) of process `pid`, started at `start` seconds
/// since the epoch, from the files under Claude Code's folder `root`;
/// `None` unless the file names this pid, agrees on its start time, holds
/// a UUID and an absolute folder, and that session's transcript exists
/// (a session with no message yet cannot be resumed).
pub(crate) fn find(root: &Path, pid: u32, start: u64) -> Option<(String, String)> {
    let path = root.join("sessions").join(format!("{pid}.json"));
    if std::fs::metadata(&path).ok()?.len() > MAX_BYTES {
        return None;
    }
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).ok()?).ok()?;
    if v.get("pid")?.as_u64()? != u64::from(pid) {
        return None;
    }
    let started = v.get("startedAt")?.as_u64()? / 1000;
    if started + START_SLACK_S < start {
        return None;
    }
    let id = v.get("sessionId")?.as_str()?;
    let cwd = v.get("cwd")?.as_str()?;
    if !crate::resumewords::uuid(id) || !Path::new(cwd).is_absolute() {
        return None;
    }
    let transcript = root
        .join("projects")
        .join(slug(cwd))
        .join(format!("{id}.jsonl"));
    transcript
        .is_file()
        .then(|| (id.to_string(), cwd.to_string()))
}

/// The session of `owner`, when it is a `claude`, under `root`.
pub(crate) fn resume_of(root: &Path, owner: ForegroundOwner) -> Option<FileResume> {
    if owner.launch.name != "claude" {
        return None;
    }
    let (id, cwd) = find(root, owner.pid, owner.start)?;
    Some(FileResume { owner, id, cwd })
}

/// What `t` should hold now: its foreground `claude`'s session when `on`
/// and the pane holds no OSC 7577 record (a report always wins), else
/// nothing. A program already vetted is not vetted again while it is the
/// same process; the session file is read afresh each time, so a
/// `/clear` or `/resume` inside Claude Code is followed.
pub(crate) fn refresh(t: &mut crate::pane::TermPane, on: bool, root: Option<&Path>) {
    let (true, Some(root)) = (on, root) else {
        t.claude_file = None;
        return;
    };
    if t.cmd.as_deref() != Some("claude") || !t.pty.resume_records().is_empty() {
        t.claude_file = None;
        return;
    }
    let fg = t.pty.foreground_pid();
    let owner = match t.claude_file.take() {
        Some(f)
            if Some(f.owner.pid) == fg && crew_term::same_process(f.owner.pid, f.owner.start) =>
        {
            Some(f.owner)
        }
        _ => t.pty.foreground_owner(),
    };
    t.claude_file = owner.and_then(|o| resume_of(root, o));
}

/// The 1 s poll's look at a terminal pane: drop resume records whose owner
/// is gone, then [`refresh`] (`on`: `resume.claude_files`). Runs before
/// the poll names the foreground program, so `cmd` is the last tick's.
pub(crate) fn sweep(t: &mut crate::pane::TermPane, on: bool) {
    t.pty.sweep_resume();
    let root = on.then(config_dir).flatten();
    refresh(t, on, root.as_deref());
}

#[cfg(test)]
#[path = "claudesessionfile_live_tests.rs"]
mod live_tests;
/// Unix only: its panes run `/bin/sh` (as [`live_tests`]'s run a shell).
#[cfg(all(test, unix))]
#[path = "claudesessionfile_pane_tests.rs"]
mod pane_tests;
#[cfg(test)]
#[path = "claudesessionfile_tests.rs"]
pub(crate) mod tests;
