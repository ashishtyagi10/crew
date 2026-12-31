//! What a failed command leaves behind, as one value: the command, how it
//! ended, where, and ITS OWN output.
//!
//! `??` used to hand the AI the last 120 lines of the screen, which after
//! `cargo test` fails is the failure, the prompt, and whatever was typed
//! since. Crew already knows where each command's output starts and stops
//! ([`crate::cmdspan`]) and, with an OSC 133 shell, how it ended — so the
//! failure can be cut out exactly. Pure: the caller reads the lines.
use std::path::Path;

use crate::cmdspan::{Span, Spans};

/// Output kept for the model: the newest lines, because errors come last.
const KEEP_LINES: usize = 120;
const KEEP_BYTES: usize = 8 * 1024;

/// A command that exited non-zero.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Failure {
    pub command: String,
    pub exit: i32,
    /// The pane's folder with `~` for home; `None` when the shell never said.
    pub cwd: Option<String>,
    /// Its output, ANSI stripped, the tail only.
    pub output: String,
}

/// The pane's most recent command, when the shell reported it failed. A
/// success, a silent shell (`exit` is `None`: not a success, but not known
/// either) and a command still running all answer `None`.
pub(crate) fn last_failed(spans: &Spans) -> Option<&Span> {
    spans
        .recent()
        .next()
        .filter(|s| s.exit.is_some_and(|c| c != 0))
}

/// The failure `span` records, with `body` as what it printed (cut out by
/// [`crate::pane::TermPane::span_text`]). `None` when the span did not fail.
pub(crate) fn failure_of(span: &Span, body: &str, cwd: Option<&Path>) -> Option<Failure> {
    let exit = span.exit.filter(|c| *c != 0)?;
    let output = crate::askbar::context_tail(&strip_ansi(body), KEEP_LINES, KEEP_BYTES);
    Some(Failure {
        command: span.line.clone().unwrap_or_else(|| span.name.clone()),
        exit,
        cwd: cwd.map(crate::disktile::short_path),
        output: output.trim_end().to_string(),
    })
}

/// `text` without terminal escapes (CSI, OSC and two-byte ones): a model
/// reads `error[E0433]`, not `ESC[1;31m` around it.
pub(crate) fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('[') => {
                for c in it.by_ref() {
                    if ('\u{40}'..='\u{7e}').contains(&c) {
                        break;
                    }
                }
            }
            Some(']') => {
                while let Some(c) = it.next() {
                    // BEL, or ESC \ (string terminator).
                    if c == '\u{7}' || (c == '\u{1b}' && it.next_if_eq(&'\\').is_some()) {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

impl Failure {
    /// `` `cargo test` failed (exit 101) in ~/code/crew``: the first line of
    /// both the composer prefill and the `??` context.
    fn headline(&self) -> String {
        let at = self
            .cwd
            .as_ref()
            .map(|c| format!(" in {c}"))
            .unwrap_or_default();
        // Redacted HERE, the one line both the prefill and `??` start from:
        // argv is shell-expanded, so a secret in a flag is the real secret.
        let command = crate::failredact::redact(&self.command);
        format!("`{command}` failed (exit {}){at}", self.exit)
    }

    /// The composer text for agent smith. A prefill, never a send: the user
    /// reads it, edits it, and presses Enter.
    pub(crate) fn prefill(&self) -> String {
        let ask = format!("{}. Find the cause and fix it.", self.headline());
        match self.output.is_empty() {
            true => ask,
            false => {
                // A fence longer than any backtick run inside the output.
                let run = self
                    .output
                    .split(|c| c != '`')
                    .map(str::len)
                    .max()
                    .unwrap_or(0);
                let fence = "`".repeat(run.max(2) + 1);
                format!("{ask}\n{fence}\n{}\n{fence}\n", self.output)
            }
        }
    }

    /// What `??` sends in place of the screen tail.
    pub(crate) fn explain_context(&self) -> String {
        format!("{}\n\n{}", self.headline(), self.output)
    }
}

#[cfg(test)]
#[path = "failctx_tests.rs"]
mod tests;
