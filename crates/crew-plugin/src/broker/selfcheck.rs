//! The check crew runs on its own work.
//!
//! Every other agentic tool worth copying ends a coding task by running
//! something: Codex runs the test command, Cline runs the build, and both do
//! it because a model's own account of what it did is the least reliable
//! signal available. Crew reported the diff and the language server's
//! diagnostics and stopped there — accurate about SYNTAX and silent about
//! whether the thing still builds.
//!
//! So: a project that declares a check command in `.crew/check` gets it run
//! after every task that changed files, and the result said in one line. It
//! is declared rather than guessed for one reason — the command spends your
//! CPU and can take minutes, and a tool that starts doing that unasked is a
//! tool people turn off. When crew can SEE what the command would probably
//! be (a `Cargo.toml`, a `package.json`) it says so once and leaves the
//! decision alone.
use std::path::{Path, PathBuf};

use crate::PluginEvent;

use super::relay::msg;
use super::session::Session;

/// What a project would likely run, by the file that gives it away. Only
/// used for the one-time note — never run on its own.
const DETECTED: &[(&str, &str)] = &[
    ("Cargo.toml", "cargo check --workspace"),
    ("package.json", "npm test"),
    ("pyproject.toml", "pytest -q"),
    ("Makefile", "make"),
];

pub(crate) fn base_dir() -> PathBuf {
    std::env::var("CREW_PROJECT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
}

/// The declared command: the first non-empty, non-comment line of
/// `.crew/check`.
pub(crate) fn command_at(base: &Path) -> Option<String> {
    let text = std::fs::read_to_string(base.join(".crew").join("check")).ok()?;
    text.lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_string)
}

/// What this project probably checks with, for the one-time note.
pub(crate) fn detected_at(base: &Path) -> Option<&'static str> {
    DETECTED
        .iter()
        .find(|(marker, _)| base.join(marker).exists())
        .map(|(_, cmd)| *cmd)
}

/// How a check ended. `sys:run` answers `Ok("exit 3\n…")` for a command that
/// RAN and failed, and `Err(…)` only for one that could not run at all — so
/// the verdict is the exit line, not the Result, and an `Err` is none.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Outcome {
    pub ok: bool,
    /// It ran to its end, so `ok` is a verdict.
    pub ran: bool,
    pub text: String,
}

pub(crate) fn outcome(result: Result<String, String>) -> Outcome {
    match result {
        Ok(text) => Outcome {
            ok: text.starts_with("exit 0\n") || text.trim() == "exit 0",
            ran: true,
            text,
        },
        Err(e) => Outcome {
            ok: false,
            ran: false,
            text: e,
        },
    }
}

/// How the command is named in the verdict: with its source, when the user
/// did not type it here. A command nobody on this machine wrote must never be
/// one nobody can trace.
pub(crate) fn named(cmd: &str, from: Option<&str>) -> String {
    match from {
        Some(f) => format!("{cmd} (from {f})"),
        None => cmd.to_string(),
    }
}

/// The line for a finished run: passed in one line, failed with the lines
/// that name the first error and the summary (`checkverdict::body`), wherever
/// in the output they were. The head of a build is its progress.
pub(crate) fn line(cmd: &str, o: &Outcome) -> String {
    let head = super::checkverdict::head(cmd, o);
    if o.ok || super::checkverdict::stopped(o) {
        return head;
    }
    format!("{head}\n{}", super::checkverdict::body(o))
}

/// The whole verdict: how the run went, and — only on a repeat — what the
/// graph remembers about the last time it went that way.
pub(crate) fn said(cmd: &str, o: &Outcome, seen: Option<&str>) -> String {
    match seen {
        Some(s) => format!("{}\n{s}", line(cmd, o)),
        None => line(cmd, o),
    }
}

/// The one-time note, when there is a command to suggest and none declared.
pub(crate) fn note(cmd: &str) -> String {
    format!(
        "tip: crew can run a check after every task that changes files \
         \u{2014} put a command in .crew/check (this looks like `{cmd}`)"
    )
}

/// What the graph keeps of a run: its verdict. One that did not finish has none.
pub(crate) fn remembered(o: &Outcome) -> Option<String> {
    o.ran.then(|| match o.ok {
        true => "passed".to_string(),
        false => format!("failed: {}", super::recall::failure_digest(&o.text)),
    })
}

/// Run the declared check after a task that changed files, and say how it
/// went. Nothing declared, nothing changed, or no shell (Windows): silent.
pub(crate) fn after_task(
    session: &Session,
    task: u64,
    changed: bool,
    repair: super::selfrepair::Repair<'_>,
    emit: &mut dyn FnMut(PluginEvent) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    if !changed || !cfg!(unix) || !super::checkcmd::enabled() {
        return Ok(());
    }
    let base = base_dir();
    let Some(d) = super::checkcmd::declared_at(&base) else {
        // Say once that this is possible, and only when we can name the
        // command — an unsolicited tip that cannot be acted on is noise.
        let told = session
            .announced_check
            .swap(true, std::sync::atomic::Ordering::Relaxed);
        return match (told, detected_at(&base)) {
            (false, Some(c)) => emit(msg("agent smith", note(c))),
            _ => Ok(()),
        };
    };
    let said_as = named(&d.cmd, d.from.as_deref());
    let cmd = d.cmd;
    let o = outcome(run(session, &cmd));
    // Asked BEFORE the verdict is written, or this failure would find itself
    // in the graph and report that it has happened before.
    let seen = (o.ran && !o.ok)
        .then(|| super::recall::seen_failing(&session.recall, &cmd, &o.text))
        .flatten();
    let passed_before = !o.ok && super::recall::lock(&session.recall).passed_last(&cmd);
    // What the check said, into the graph: "the tests fail on this" is a
    // fact about this project, and the next session should not have to
    // rediscover it.
    super::recall::record(
        &session.recall,
        &format!("check: {cmd}"),
        remembered(&o).as_deref(),
    );
    emit(msg("agent smith", said(&said_as, &o, seen.as_deref())))?;
    if o.ok {
        return Ok(());
    }
    // The tree the task ran in, as `stdio::report_changes` reads it: the one
    // its checkpoint pinned, so the diff is exactly what this task did.
    let dir = std::env::current_dir().ok();
    let failure = super::selfrepair::Failure {
        task,
        cmd: &cmd,
        o: &o,
        seen: seen.as_deref(),
        passed_before,
        dir: dir.as_deref(),
    };
    super::selfrepair::take_one_pass(session, &failure, repair, emit)
}

/// `cmd`, until it ends, its time is up or the task is stopped: a check goes on after the answer is
/// out, with the pane still busy, so Esc has to reach it.
pub(crate) fn run(session: &Session, cmd: &str) -> Result<String, String> {
    super::sysrun::run_until(cmd, &session.cancel)
}

#[cfg(test)]
#[path = "selfcheck_tests.rs"]
mod tests;
