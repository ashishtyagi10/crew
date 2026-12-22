//! The safe set: what autopilot may approve with nobody watching.
//!
//! The user's call (2026-12-20): reads, edits inside the project, and build,
//! test and lint commands. Network, installs, `git push` and any other write
//! to a remote, deletes, and anything outside the project go to the person.
//! This is checked here, in code, on what the dialog names; the decider
//! (a model reading untrusted screen text) never widens it.
//!
//! Precision over coverage: a command not on the list is handed off, not
//! guessed at. A hand-off costs the person one look; a wrong approval can cost
//! them their work.
use std::path::{Component, Path};

use crate::autopilotask::Ask;

/// Whether `ask` may be answered without the person, in the project at
/// `project`. `Err` says why not, for the hand-off notice.
pub(crate) fn check(ask: &Ask, project: Option<&Path>) -> Result<(), String> {
    match ask {
        Ask::Question => Ok(()),
        Ask::Secret => Err("it asks for a password or code".into()),
        Ask::Opaque => Err("crew cannot tell what this dialog would allow".into()),
        Ask::Edit(path) => match in_project(path, project) {
            true if is_private(path) => Err(format!("it edits {path}")),
            true => Ok(()),
            false => Err(format!("{path} is outside the project")),
        },
        Ask::Command(cmd) => command(cmd, project),
    }
}

/// A shell command is safe when every piece of it is on the list, it builds
/// no command of its own (`$(…)`, backticks), and it writes no file by `>`.
pub(crate) fn command(cmd: &str, project: Option<&Path>) -> Result<(), String> {
    if let Some(why) = crew_plugin::danger::of(cmd) {
        return Err(format!("it {why}"));
    }
    // `$(…)`, `${…}`, `$HOME`: what runs or what is read is not on screen.
    if cmd.contains('$') || cmd.contains('`') || cmd.contains("<(") {
        return Err("it expands something the screen does not show".into());
    }
    // Sending output to the terminal or nowhere writes no file.
    let quiet = ["2>&1", "2>/dev/null", ">/dev/null", "> /dev/null"]
        .iter()
        .fold(cmd.to_string(), |c, r| c.replace(r, " "));
    if quiet.contains('>') {
        return Err("it writes a file by redirect".into());
    }
    for piece in quiet.split(['\n', ';', '&', '|']) {
        let all: Vec<&str> = piece.split_whitespace().collect();
        let env = all.iter().take_while(|w| is_assignment(w));
        if let Some(v) = env
            .clone()
            .find(|w| !QUIET_ENV.iter().any(|k| w.starts_with(&format!("{k}="))))
        {
            return Err(format!("it sets {v}"));
        }
        let words: Vec<&str> = all[env.count()..].to_vec();
        let Some(&first) = words.first() else {
            continue;
        };
        if !crate::autopilotallow::allowed(first, &words[1..]) {
            return Err(format!(
                "`{}` is not a read, build or test",
                words.join(" ")
            ));
        }
        if let Some(f) = words[1..]
            .iter()
            .find(|w| DENY_FLAGS.iter().any(|f| flag_is(w, f)))
        {
            return Err(format!("{f} runs or writes something"));
        }
        // `--manifest-path=/x` names a path too.
        let paths = words[1..]
            .iter()
            .map(|w| w.rsplit_once('=').map_or(*w, |(_, v)| v));
        for p in paths {
            if is_path(p) && !in_project(p, project) {
                return Err(format!("it reaches {p}, outside the project"));
            }
            if is_private(p) {
                return Err(format!("it reads {p}"));
            }
        }
    }
    Ok(())
}

/// Environment a command may be given: colour and logging, nothing that
/// swaps the program run (`RUSTC_WRAPPER`, `LD_PRELOAD`, `PATH`, …).
const QUIET_ENV: &[&str] = &[
    "RUST_LOG",
    "RUST_BACKTRACE",
    "CARGO_TERM_COLOR",
    "NO_COLOR",
    "FORCE_COLOR",
    "CI",
];

/// Flags that run another program or write a file, on any command.
const DENY_FLAGS: &[&str] = &[
    "--pre",
    "--pre-glob",
    "--output",
    "-fprintf",
    "-fls",
    "-fprint",
    "-fprint0",
    "-toolexec",
    "--ext-diff",
    "--textconv",
    "--config",
    "--exec",
    "-exec",
    "-execdir",
    "-ok",
    "-okdir",
    "-delete",
];

/// `w` is the flag `f`, alone or as `f=value`.
fn flag_is(w: &str, f: &str) -> bool {
    w == f || w.starts_with(&format!("{f}="))
}

/// `FOO=1 cargo test`: the assignment is not the command.
fn is_assignment(w: &str) -> bool {
    w.split_once('=').is_some_and(|(k, _)| {
        !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// An argument that names a place on disk outside the current directory.
fn is_path(w: &str) -> bool {
    let w = w.trim_matches(['"', '\'']);
    w.starts_with('/') || w.starts_with('~') || w.split('/').any(|c| c == "..")
}

/// Whether `path` (as a dialog or command names it) stays inside `project`.
/// Relative paths without `..` do; absolute ones must sit under it. With no
/// project known, only relative ones do.
fn in_project(path: &str, project: Option<&Path>) -> bool {
    let p = Path::new(path.trim_matches(['"', '\'']));
    if p.components().any(|c| c == Component::ParentDir) || path.starts_with('~') {
        return false;
    }
    match p.is_absolute() {
        false => true,
        true => project.is_some_and(|root| root.parent().is_some() && p.starts_with(root)),
    }
}

/// Files that are not autopilot's to read or write, inside the project or
/// not: secrets, the repository's own machinery, and the agents' settings
/// (an agent that may edit those can allow itself everything).
fn is_private(path: &str) -> bool {
    Path::new(path.trim_matches(['"', '\'']))
        .components()
        .any(|c| {
            let c = c.as_os_str().to_string_lossy();
            [".git", ".claude", ".codex", ".mcp.json"].contains(&&*c)
                || c.starts_with(".env")
                || c == ".ssh"
                || c == ".netrc"
                || c.ends_with(".pem")
                || c.starts_with("id_rsa")
                || c.starts_with("id_ed25519")
        })
}

#[cfg(test)]
#[path = "autopilotsafe_tests.rs"]
mod tests;
