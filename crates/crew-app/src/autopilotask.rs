//! What a blocked pane is asking for, read from its screen.
//!
//! Autopilot approves only the safe set (reads, edits inside the project,
//! builds and tests: the user's call, 2026-12-20), so before any model is
//! asked, crew must know WHAT the dialog would allow. That is read here from
//! the shapes Claude Code and Codex draw. A permission dialog whose subject
//! cannot be read is [`Ask::Opaque`], and opaque goes to the person.

use crate::autopilotdialog::Dialog;

/// The rows a dialog's subject is looked for in, counted up from the bottom.
const LOOK_ROWS: usize = 24;

/// Words that make a dialog a request for permission, not a plain question.
const PERMISSION: &[&str] = &[
    "trust",
    "allow",
    "permission",
    "approve",
    "proceed",
    "would you like to run",
    "run the following",
    "make the following edits",
    "do you want to make",
    "do you want to create",
    "do you want to overwrite",
    "do you want to delete",
];

/// What the pane is holding for an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Ask {
    /// Run this shell command.
    Command(String),
    /// Write to this file (as the dialog names it).
    Edit(String),
    /// Permission for something crew cannot read off the screen.
    Opaque,
    /// A question that grants nothing: which option, what next, y/n on a plain
    /// question. The decider may answer it.
    Question,
    /// It wants a password, passphrase or code. Crew never types secrets.
    Secret,
}

/// Read `rows` (the pane's screen, top to bottom). `cols` is the pane's width:
/// a command row that fills it may have wrapped, so its tail is unseen.
pub(crate) fn of(rows: &[String], cols: u16) -> Ask {
    let tail = tail(rows);
    if is_secret(&tail) {
        return Ask::Secret;
    }
    let low: Vec<String> = tail.iter().map(|r| r.to_lowercase()).collect();
    match crate::autopilotdialog::read(rows, cols) {
        Some(Dialog::Command(read)) => return read.map_or(Ask::Opaque, Ask::Command),
        Some(Dialog::Edit(read)) => return read.map_or(Ask::Opaque, Ask::Edit),
        None => {}
    }
    if let Some(cmd) = codex_command(&tail) {
        // A row that fills the pane may have wrapped: its end is unseen.
        let fits = cmd.lines().all(|l| l.chars().count() + 4 < cols as usize);
        return if fits { Ask::Command(cmd) } else { Ask::Opaque };
    }
    let permission = low.iter().any(|r| PERMISSION.iter().any(|w| r.contains(w)));
    match permission {
        true => Ask::Opaque,
        false => Ask::Question,
    }
}

/// The last [`LOOK_ROWS`] rows, trimmed, empty rows kept (they end blocks).
fn tail(rows: &[String]) -> Vec<String> {
    let end = rows
        .iter()
        .rposition(|r| !r.trim().is_empty())
        .map_or(0, |i| i + 1);
    let start = end.saturating_sub(LOOK_ROWS);
    rows[start..end]
        .iter()
        .map(|r| r.trim().to_string())
        .collect()
}

/// A password, passphrase, PIN or one-time code asked for on the bottom rows.
fn is_secret(tail: &[String]) -> bool {
    const WORDS: &[&str] = &[
        "password",
        "passphrase",
        "passcode",
        "pin:",
        "verification code",
        "one-time",
        "2fa",
        "otp:",
        "token:",
        "api key:",
        "secret:",
    ];
    tail.iter()
        .rev()
        .filter(|r| !r.is_empty())
        .take(3)
        .any(|r| WORDS.iter().any(|w| r.to_lowercase().contains(w)))
}

/// Codex: the command on a `$ ` row above the options, and any rows it runs
/// on to before the blank one.
fn codex_command(tail: &[String]) -> Option<String> {
    let at = tail.iter().rposition(|r| r.starts_with("$ "))?;
    let rest = tail[at + 1..].iter().take_while(|r| !r.is_empty());
    let cmd: Vec<&str> = std::iter::once(tail[at][2..].trim())
        .chain(rest.map(|r| r.as_str()))
        .collect();
    Some(cmd.join("\n"))
}

#[cfg(test)]
#[path = "autopilotask_tests.rs"]
mod tests;
