//! Where a word from a dialog points: outside the project, or at a file that
//! is not autopilot's to touch.
//!
//! Judged on the text alone, with one rule on every system. `std::path` reads
//! a path the way the machine it runs on does: `/etc/passwd` has no drive, so
//! on Windows it is not "absolute", and v0.30.46 took it for a project file
//! there while every test on a Mac passed.
use std::path::Path;

/// A command's word as the shell hands it on: `"-delete"` and `-del\ete` are
/// both `-delete`.
pub(crate) fn plain(word: &str) -> String {
    word.replace(['"', '\'', '\\'], "")
}

/// A command's word both ways a backslash can be meant: an escape (Unix
/// shells) and a separator (Windows). It must be fine as either.
pub(crate) fn readings(word: &str) -> [String; 2] {
    let slashed = word.replace(['"', '\''], "").replace('\\', "/");
    [slashed, plain(word)]
}

/// Every place `word` may name: itself, what follows each `=`, and what is
/// glued to a short flag (`-C/x`).
pub(crate) fn names(word: &str) -> Vec<&str> {
    let mut v = vec![word];
    v.extend(word.match_indices('=').map(|(i, _)| &word[i + 1..]));
    if word.starts_with('-') && !word.starts_with("--") {
        v.extend(word.char_indices().nth(2).map(|(i, _)| &word[i..]));
    }
    v
}

/// Whether `path` stays inside `project`. Relative paths without `..` do;
/// one from a root or a drive must sit under it, which nothing does when no
/// project is known.
pub(crate) fn in_project(path: &str, project: Option<&Path>) -> bool {
    if path.starts_with('~') || path.split(['/', '\\']).any(|c| c.trim_end() == "..") {
        return false;
    }
    if !path.starts_with(['/', '\\']) && !has_drive(path) {
        return true;
    }
    project.is_some_and(|root| root.parent().is_some() && Path::new(path).starts_with(root))
}

/// `C:\x`, `C:/x`, and `C:x` (that drive's own current directory), but not
/// the `a::b` of a test's name.
fn has_drive(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() > 1 && b[0].is_ascii_alphabetic() && b[1] == b':' && b.get(2) != Some(&b':')
}

/// Files that are not autopilot's to read or write, inside the project or
/// not: secrets, the repository's own machinery, and the agents' settings
/// (an agent that may edit those can allow itself everything). Case, and the
/// dots and spaces Windows drops from a name's end, do not hide one.
pub(crate) fn is_private(path: &str) -> bool {
    path.split(['/', '\\', ':']).any(|c| {
        let c = c.to_lowercase();
        let c = c.trim_end_matches(['.', ' ']);
        [".git", ".claude", ".codex", ".mcp.json", ".ssh", ".netrc"].contains(&c)
            || [".env", "id_rsa", "id_ed25519", "git~"]
                .iter()
                .any(|p| c.starts_with(p))
            || c.ends_with(".pem")
            // `.e*` may be any of them.
            || (c.starts_with('.') && c.contains(['*', '?', '[']))
    })
}

#[cfg(test)]
#[path = "autopilotpath_tests.rs"]
mod tests;
