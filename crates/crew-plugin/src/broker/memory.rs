//! Project memory (à la Claude Code's `#` shortcut): a `#note` line in the
//! `/crew` pane appends a standing preference to `./.crew/memory.md`, and
//! every relay/fan prompt carries the merged memory (user-level
//! `~/.config/crew/memory.md` first, project second) — so the crew follows
//! your conventions without being retold each task. Asking ("what do you
//! remember?") shows it — the memory rides the relay prompt, so any reply
//! surfaces it. Unlike skills (per-task playbooks), memory is always on.
use std::path::{Path, PathBuf};

/// Merged-memory budget interpolated into prompts. Clipped with a marker so a
/// sprawling memory file can't crowd out the task.
const MEM_CAP: usize = 2048;

/// The project dir the memory file lives under. Mirrors `sessionlog::base_dir`
/// exactly, and for the same reason: `CREW_PROJECT_DIR` overrides the process
/// CWD (the test seam); production never sets it.
pub(super) fn base_dir() -> PathBuf {
    std::env::var("CREW_PROJECT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
}

/// `#note` handler: append to the project memory file. The one-line
/// confirmation to show in the pane, or why nothing was kept.
pub(crate) fn remember(note: &str) -> Result<String, String> {
    remember_at(&base_dir(), note)
}

/// Testable core of [`remember`]: append `- note` to `base/.crew/memory.md`,
/// creating the directory on first use.
pub(crate) fn remember_at(base: &Path, note: &str) -> Result<String, String> {
    let note = note.trim();
    if note.is_empty() {
        return Err("usage: #<note to remember> — appended to ./.crew/memory.md".into());
    }
    let dir = base.join(".crew");
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return Err(format!("memory: cannot create {}: {e}", dir.display()));
    }
    let path = dir.join("memory.md");
    let mut text = std::fs::read_to_string(&path).unwrap_or_default();
    text.push_str(&format!("- {note}\n"));
    match std::fs::write(&path, &text) {
        Ok(()) => Ok(format!(
            "remembered ({} note{}) — .crew/memory.md",
            text.lines().count(),
            if text.lines().count() == 1 { "" } else { "s" }
        )),
        Err(e) => Err(format!("memory: cannot write {}: {e}", path.display())),
    }
}

/// The merged memory text: user file then project file, clipped to
/// [`MEM_CAP`]. `None` when neither exists or both are blank.
pub(crate) fn load() -> Option<String> {
    let user = dirs::config_dir().map(|d| d.join("crew").join("memory.md"));
    load_from(user.as_deref(), &base_dir().join(".crew").join("memory.md"))
}

/// Testable core of [`load`].
pub(crate) fn load_from(user: Option<&Path>, project: &Path) -> Option<String> {
    let read = |p: &Path| {
        std::fs::read_to_string(p)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };
    let mut merged = String::new();
    if let Some(u) = user.and_then(read) {
        merged.push_str(&u);
    }
    if let Some(p) = read(project) {
        if !merged.is_empty() {
            merged.push('\n');
        }
        merged.push_str(&p);
    }
    if merged.is_empty() {
        return None;
    }
    if merged.len() > MEM_CAP {
        let mut cut = MEM_CAP;
        while !merged.is_char_boundary(cut) {
            cut -= 1;
        }
        merged.truncate(cut);
        merged.push_str("\n… (memory clipped)");
    }
    Some(merged)
}

/// Prepend the project card, what changed (for a task about something that
/// broke, `whatchanged`), the project's instructions and the loaded memory to
/// a task prompt, and what the user's prompt hook printed for it; the task passes through untouched when there is none of
/// them. The card leads: where the agent stands comes before the rules for
/// standing there. `asked` is the request as the user typed it, which is
/// what decides whether the diff rides along; `task` may already carry the
/// skill catalog and recalled turns, whose words are not the user's.
pub(crate) fn with_memory(task: &str, asked: &str) -> String {
    let rest = prepend_all(super::agentsmd::block().map(|(b, _)| b), load(), task);
    let rest = match super::whatchanged::block(asked) {
        Some(changed) => format!("{changed}\n{rest}"),
        None => rest,
    };
    // What the user's prompt hook said for this task (`hookprompt`), just under the project card.
    let rest = match super::session::hooks::prompt_block() {
        Some(said) => format!("{said}\n\n{rest}"),
        None => rest,
    };
    match super::projectcard::block() {
        Some(card) => format!("{card}\n\n{rest}"),
        None => rest,
    }
}

/// Testable core of [`with_memory`]. The repo's instructions come first and
/// the user's memory second: both are standing rules, and when they disagree
/// the one the user typed into THIS crew is the one that was meant.
pub(crate) fn prepend_all(project: Option<String>, mem: Option<String>, task: &str) -> String {
    let task = prepend(mem, task);
    match project {
        None => task,
        Some(p) => format!(
            "PROJECT INSTRUCTIONS (this repository's own AGENTS.md/CLAUDE.md \
             — follow them):\n{p}\n\n{task}"
        ),
    }
}

/// Testable core of [`with_memory`]'s memory half.
pub(crate) fn prepend(mem: Option<String>, task: &str) -> String {
    match mem {
        None => task.to_string(),
        Some(m) => format!(
            "STANDING MEMORY (the user's saved preferences — always follow \
             them):\n{m}\n\nTASK:\n{task}"
        ),
    }
}

#[cfg(test)]
#[path = "memory_tests.rs"]
mod tests;
