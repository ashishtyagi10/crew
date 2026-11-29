//! Session persistence (à la Claude Code's `--continue` / OpenCode sessions):
//! the broker auto-saves the conversation — the user's tasks and every agent
//! reply — to `./.crew/session-live.md` as it streams. On the next broker
//! start the live log rotates to `./.crew/last-session.md`, and `/resume`
//! folds its tail into the next task as restored context, so a fresh `/crew`
//! pane can pick up where the last one left off.
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// On-disk budget for the live log; past this the oldest half is folded into
/// a compact summary header (or dropped, keyless — `compact::fold_log`).
const LOG_CAP: usize = 32 * 1024;
/// How much of the previous session `/resume` folds into the next task.
const RESUME_CAP: usize = 2048;

/// The restored-context slot: set by `/resume`, consumed by the next task.
pub(crate) type SharedResume = Arc<Mutex<Option<String>>>;

fn live(base: &Path) -> PathBuf {
    base.join(".crew").join("session-live.md")
}

fn last(base: &Path) -> PathBuf {
    base.join(".crew").join("last-session.md")
}

/// The project dir the log lives under. Mirrors `specialists::base_dir`
/// exactly, and for the same reason: `CREW_PROJECT_DIR` overrides the process
/// CWD — the seam tests use, since lib tests share one CWD and cannot each
/// chdir. Production never sets it: the broker's CWD *is* the project. Before
/// this seam existed, `rotate`/`append`/`tail` hardcoded `Path::new(".")`, so
/// any in-process test that reached them (not just the ones written against
/// `specialists`) wrote a real `./.crew/session-live.md` into the crate's own
/// working tree.
pub(super) fn base_dir() -> PathBuf {
    std::env::var("CREW_PROJECT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
}

/// Broker startup: the previous run's live log becomes the resumable
/// last-session file (a crash still leaves it resumable); a fresh log begins.
pub(crate) fn rotate_at(base: &Path) {
    let (lv, la) = (live(base), last(base));
    let moved = lv.exists();
    if moved {
        let _ = std::fs::rename(&lv, &la);
    }
    let _ = std::fs::remove_file(&lv);
    super::decide::log::rotate(base, moved);
}

/// Log one event on its way to the pane, if it is a line of conversation —
/// the funnel every emitter goes through (`stdio::emit`), so a reply is
/// logged once, under the name it was sent under.
pub(crate) fn note(ev: &crate::PluginEvent) {
    if let crate::PluginEvent::Message { sender, text, .. } = ev {
        append(sender, text);
    }
}

/// Append one line of conversation to the live log (best-effort — logging
/// must never break the relay). Empty text and the bare `agent smith` voice
/// — his chrome — are skipped; his answers go out as `agent smith → user`
/// and are logged like any agent's reply. The file is capped at [`LOG_CAP`]
/// by folding the oldest half.
pub(crate) fn append(sender: &str, text: &str) {
    if super::forkseed::is_fork() {
        return; // the log belongs to the pane this one was forked from
    }
    append_at(&base_dir(), sender, text);
}

pub(crate) fn append_at(base: &Path, sender: &str, text: &str) {
    let text = text.trim();
    if text.is_empty() || sender == "agent smith" || sender == "crew" {
        return;
    }
    let path = live(base);
    if std::fs::create_dir_all(path.parent().unwrap()).is_err() {
        return;
    }
    let mut log = std::fs::read_to_string(&path).unwrap_or_default();
    log.push_str(&format!("{sender}: {text}\n"));
    if log.len() > LOG_CAP {
        // The oldest half is summarized into a retained header when a
        // provider can serve the call; keyless/mock (or a failed call)
        // drops it at a line boundary, as before (see `compact::fold_log`).
        log = super::compact::fold_log(&log, LOG_CAP, super::compact::live_summarizer());
    }
    let _ = std::fs::write(&path, log);
}

/// The tail of the previous session, at most [`RESUME_CAP`] chars on a line
/// boundary. `None` when there is nothing to resume.
pub(crate) fn tail() -> Option<String> {
    tail_at(&base_dir())
}

pub(crate) fn tail_at(base: &Path) -> Option<String> {
    let text = std::fs::read_to_string(last(base)).ok()?;
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if text.len() <= RESUME_CAP {
        return Some(text.to_string());
    }
    let mut start = text.len() - RESUME_CAP;
    while start < text.len() && !text.is_char_boundary(start) {
        start += 1;
    }
    let cut = text[start..].find('\n').map_or(start, |i| start + i + 1);
    Some(text[cut..].trim().to_string())
}

/// How much of a previous session is sitting here, as a sentence — or `None`
/// when there is nothing to resume.
///
/// The log rotated into a resumable file for ages and said so nowhere: a
/// capability nobody knows about is a capability nobody has.
///
/// It ANNOUNCES rather than resumes. Folding yesterday's conversation into
/// today's first task spends context nobody asked for, and yesterday's task is
/// as often unrelated as not; that call stays the user's.
pub(crate) fn resume_offer_at(base: &Path) -> Option<String> {
    let lines = tail_at(base)?
        .lines()
        .filter(|l| !l.trim().is_empty())
        .count();
    (lines > 0).then(|| {
        format!(
            "{lines} message{} from your last session here \u{2014} say \
             \u{201c}pick up where we left off\u{201d} to fold them into the \
             next task",
            if lines == 1 { "" } else { "s" },
        )
    })
}

/// Restore the previous session: load its tail into the session's resume
/// slot, to be folded into the next task. Was the `/resume` arm in
/// `commands::handle`; the command retired, and the intent router (a plain
/// "pick up where we left off") is now the only caller.
pub(crate) fn resume_cmd(
    session: &super::session::Session,
    emit: &mut dyn FnMut(crate::PluginEvent) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    resume_at(session, &base_dir(), emit)
}

/// [`resume_cmd`] over the project at `base`, the seam its test needs.
pub(super) fn resume_at(
    session: &super::session::Session,
    base: &Path,
    emit: &mut dyn FnMut(crate::PluginEvent) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let m = match tail_at(base) {
        Some(prev) => {
            let n = prev.len();
            *session.resume.lock().unwrap_or_else(|e| e.into_inner()) = Some(prev);
            super::decide::log::restore_last(&session.decisions, base);
            format!(
                "restored {n} chars of the previous session — the next \
                 task carries it as context"
            )
        }
        None => "nothing to resume — no previous session found".into(),
    };
    emit(super::relay::msg("agent smith", m))
}

/// Consume a pending `/resume` context (if any) and fold it into `task` as
/// restored context — the one fold every arm (relay, swarm) shares, so none
/// can silently drop what the user asked to restore. The session log still
/// records the user's original, unfolded `task` text.
pub(crate) fn fold_resume(session: &super::session::Session, task: &str) -> String {
    let resumed = session
        .resume
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    match resumed {
        Some(prev) => with_resume(&prev, task),
        None => task.to_string(),
    }
}

/// Wrap the next task with restored context (the resume payload).
pub(crate) fn with_resume(prev: &str, task: &str) -> String {
    format!(
        "PREVIOUS SESSION (restored context — the conversation so far):\n\
         {prev}\n\nCURRENT TASK:\n{task}"
    )
}

#[cfg(test)]
#[path = "sessionlog_tests.rs"]
mod tests;
