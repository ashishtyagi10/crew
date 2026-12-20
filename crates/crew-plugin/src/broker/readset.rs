//! A whole-file write waits until the task has read the file.
//!
//! `sys:write_file` replaces ALL of a file. An agent that never looked at one
//! (it guessed what was in it, or meant to "update" it) wrote back what it
//! imagined, and everything it did not reproduce was gone, under a result
//! that said the write succeeded. Claude Code's `Write` refuses to overwrite a
//! file that was not `Read` first; this is the same rule, kept per task,
//! because what a file held when an earlier task read it says nothing about
//! it now.
//!
//! What counts: a `sys:read_file` of the file, any page or line of it, since
//! the agent that read one page was shown where the rest is; and a
//! `sys:write_file` of it this task, since then the agent wrote every byte.
//! `sys:edit` is not held to it (it matches exact text, so it cannot clobber
//! blind), and does not count toward it, because an edit shows the lines it
//! changed and not the file. A file that does not exist yet is written freely.
//!
//! A read is a picture of the file as it was. When the file changes after it
//! (another task, a formatter, the user in an editor), replacing it from that
//! picture undoes the change unseen, so a write over a file whose size or
//! modification time moved since this task last saw it is refused too (Claude
//! Code's "modified since read"). The task's own `sys:edit` of a file it read
//! keeps the picture current, but only if the file had not changed before the
//! edit: an edit landing on someone else's change leaves the picture stale, and
//! that edit's result says the file changed (once per change), so the model
//! re-reads rather than trusting what it remembers or puzzling over a miss. A
//! post-tool hook that rewrites the file (a formatter) is a change too: the
//! next write needs a read. Workers inside one task share one set, so between
//! them this is no lock.
//!
//! What it costs: one read the first time a task means to replace a file it
//! never opened, which is exactly the read that was missing; one `stat` per
//! read, write and edit.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::SystemTime;

#[cfg(test)]
#[path = "readset_tests.rs"]
mod tests;

/// The files one task has read or written whole, each with the stamp it had
/// when this task last saw it.
#[derive(Default)]
pub(crate) struct ReadSet {
    seen: Mutex<HashMap<PathBuf, Stamp>>,
}

/// What says a file changed: its size and its modification time. Coarse
/// clocks (a filesystem with whole-second mtimes) can miss a same-size change
/// inside one second; this is a backstop, not a lock.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Stamp(u64, Option<SystemTime>);

/// A file this task saw, then edited after it had changed under it: no real
/// file has this stamp, so a write stays refused until the next read.
const STALE: Stamp = Stamp(u64::MAX, None);

impl ReadSet {
    /// A task's set, with nothing in it.
    pub(crate) fn new() -> Arc<Self> {
        Arc::default()
    }

    /// Before a `sys` call runs: a whole-file write over a file this task has
    /// not read is refused, and the file is left as it was. Anything the check
    /// cannot read (no path, bad JSON, nothing there) passes, so the tool's
    /// own error, or its own success, is what the agent sees.
    ///
    /// An edit is never refused, but the first edit to find its file changed
    /// since this task saw it gets back a note for the model ([`told`]): the
    /// same moment its stamp is poisoned, so said once per change.
    pub(crate) fn check(&self, tool: &str, args: &str) -> Result<Option<String>, String> {
        let edit = tool == "edit";
        if !edit && tool != "write_file" {
            return Ok(None);
        }
        let Some(path) = super::lspwarm::path_arg(args) else {
            return Ok(None);
        };
        let Some((k, now)) = key(&path) else {
            return Ok(None);
        };
        let mut seen = self.lock();
        if edit {
            // The edit itself is safe (exact text), but the change it lands on
            // was never seen: its refresh must not launder that change.
            let Some(then) = seen.get_mut(&k).filter(|then| **then != now) else {
                return Ok(None);
            };
            let first = *then != STALE;
            *then = STALE;
            return Ok(first.then(|| format!(
                "note: {} changed since this task read it (a command, a hook, another task or the user) \u{2014} what you remember of it may be out of date; read it again (sys:read_file)",
                path.display()
            )));
        }
        match seen.get(&k) {
            None => Err(format!(
                "{} exists and has not been read this task \u{2014} read it first (sys:read_file), or change part of it with sys:edit",
                path.display()
            )),
            Some(then) if *then != now => Err(format!(
                "{} changed since this task read it \u{2014} read it again (sys:read_file) before replacing it, or change part of it with sys:edit",
                path.display()
            )),
            Some(_) => Ok(None),
        }
    }

    /// After a `sys` call succeeded: remember the file a read or a whole-file
    /// write was about, as it is now. An edit of a file already seen moves its
    /// stamp along (the task made that change); an edit of one never read
    /// still does not count as a read.
    pub(crate) fn saw(&self, tool: &str, args: &str) {
        let edit = tool == "edit";
        if !edit && !matches!(tool, "read_file" | "write_file") {
            return;
        }
        let Some((k, now)) = super::lspwarm::path_arg(args).as_deref().and_then(key) else {
            return;
        };
        let mut seen = self.lock();
        if !edit || seen.get(&k).is_some_and(|then| *then != STALE) {
            seen.insert(k, now);
        }
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<PathBuf, Stamp>> {
        self.seen.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// An edit's result, Ok or not, with `check`'s note on it: a miss on a file
/// that moved is explained by the move, a hit landed on lines unseen.
pub(crate) fn told(out: Result<String, String>, note: Option<String>) -> Result<String, String> {
    let Some(note) = note else { return out };
    let add = |t: String| format!("{t}\n{note}");
    out.map(add).map_err(add)
}

/// The file `path` names, one key however it was spelled (`./a.rs`, a link to
/// it, its absolute path), with its stamp now, or `None` when no file is there. Only a file that
/// exists needs a key: a read that succeeded and a write that just landed
/// both have one, and the check only asks about a file that is there. A
/// relative path resolves against the broker's working directory, as the
/// tools resolve it.
fn key(path: &Path) -> Option<(PathBuf, Stamp)> {
    let m = std::fs::metadata(path).ok().filter(|m| m.is_file())?;
    Some((path.canonicalize().ok()?, Stamp(m.len(), m.modified().ok())))
}
