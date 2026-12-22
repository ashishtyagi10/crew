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
use std::path::Path;

use crate::autopilotask::Ask;
use crate::autopilotpath::{in_project, is_private, names, plain, readings};

/// Whether `ask` may be answered without the person, in the project at
/// `project`. `Err` says why not, for the hand-off notice.
pub(crate) fn check(ask: &Ask, project: Option<&Path>) -> Result<(), String> {
    match ask {
        Ask::Question => Ok(()),
        Ask::Secret => Err("it asks for a password or code".into()),
        Ask::Opaque => Err("crew cannot tell what this dialog would allow".into()),
        Ask::Edit(path) => {
            let path = path.trim_matches(['"', '\'']);
            if !in_project(path, project) || !in_project(&path.replace('\\', "/"), project) {
                return Err(format!("{path} is outside the project"));
            }
            match is_private(path) {
                true => Err(format!("it edits {path}")),
                false => Ok(()),
            }
        }
        Ask::Command(cmd) => command(cmd, project),
    }
}

/// A shell command is safe when every piece of it is on the list, it builds
/// no command of its own (`$(…)`, backticks), and it writes no file by `>`.
pub(crate) fn command(cmd: &str, project: Option<&Path>) -> Result<(), String> {
    if let Some(why) = crew_plugin::danger::of(cmd) {
        return Err(format!("it {why}"));
    }
    // `$(…)`, `$HOME`, `{a,b}`: what runs or what is read is not on screen.
    if cmd.contains(['$', '`', '{']) || cmd.contains("<(") {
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
        let typed = &all[env.count()..];
        let plain: Vec<String> = typed.iter().map(|w| plain(w)).collect();
        let words: Vec<&str> = plain.iter().map(String::as_str).collect();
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
        for word in typed.iter().skip(1).flat_map(|w| readings(w)) {
            for p in names(&word) {
                if !in_project(p, project) {
                    return Err(format!("it reaches {p}, outside the project"));
                }
                if is_private(p) {
                    return Err(format!("it reads {p}"));
                }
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
    "--exec-path",
    "--open-files-in-pager",
    "--hostname-bin",
    "-exec",
    "-execdir",
    "-ok",
    "-okdir",
    "-delete",
];

/// `w` is the flag `f`, alone or as `f=value`. A long flag may be cut short
/// (`--outp=x`), which git and the GNU tools accept.
fn flag_is(w: &str, f: &str) -> bool {
    let name = w.split_once('=').map_or(w, |(n, _)| n);
    name == f || (name.len() > 2 && name.starts_with("--") && f.starts_with(name))
}

/// `FOO=1 cargo test`: the assignment is not the command.
fn is_assignment(w: &str) -> bool {
    w.split_once('=').is_some_and(|(k, _)| {
        !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

#[cfg(test)]
#[path = "autopilotsafe_tests.rs"]
mod tests;
