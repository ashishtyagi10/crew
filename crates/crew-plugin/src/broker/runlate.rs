//! What is said of a command killed at its time limit or by a stop, and read back from it.
//!
//! Everything it had printed was read and thrown away, and "timed out after 120s" alone cannot tell
//! a slow suite from one hung test. The last lines can: they are where it was. One message serves
//! the agent's `sys:run`, `!cmd` and the project's check.
//!
//! Only the unix `sysrun` writes one, and the Windows job builds with `-D warnings`.
#![cfg_attr(not(unix), allow(dead_code))]
use std::time::Duration;

use crew_hive::failexcerpt;

const OPENS: &str = "timed out after ";
/// Not "by you": a spent budget and an unanswered spend cap stop a task too (`spendcap`).
const STOPPED: &str = "its task was stopped; ";
/// A command whose task was stopped before it ran.
pub(super) const NOT_STARTED: &str = "its task was stopped; the command was not started";
const STDERR: &str = "--- stderr ---";

/// Bytes kept of the end of each stream. Both fit what the thread keeps of a `!cmd`
/// (`thread::ANSWER_CAP`), which cuts from the end.
const KEPT: usize = 1_200;

/// Lines of the output the pane's verdict on a check shows.
const SHOWN: usize = 3;

/// The two streams as `sysrun::drain` read them, each with whether it was cut at 64 KB.
pub(super) type Printed = ((String, bool), (String, bool));

/// Why a running command was killed.
#[derive(Clone, Copy)]
pub(super) enum Killed {
    /// Still running at this limit.
    Late(Duration),
    /// Its task was stopped.
    Stopped,
}

/// The message: why it was killed, the knob that raises a limit (one that only says no leaves the
/// user to guess that it is adjustable at all), and what the command had `printed`. `None` when
/// something it left running still holds the pipes: then nothing is claimed about the output.
pub(super) fn said(why: Killed, printed: Option<Printed>) -> String {
    let head = match why {
        Killed::Late(limit) => {
            format!("{OPENS}{limit:?}; command killed \u{2014} raise it with CREW_SYS_TIMEOUT_MS")
        }
        Killed::Stopped => format!("{STOPPED}command killed"),
    };
    let Some(((out, out_cut), (err, err_cut))) = printed else {
        return head;
    };
    let (out, err) = (out.trim_end(), err.trim_end());
    if out.is_empty() && err.is_empty() {
        return format!("{head}; it had printed nothing");
    }
    // What a chatty command printed past the cap was dropped, so its end is not THE end.
    let had = match out_cut || err_cut {
        true => "it had printed more than 64 KB, up to there:",
        false => "it had printed:",
    };
    let mut text = format!("{head}; {had}");
    if !out.is_empty() {
        text = format!("{text}\n{}", super::runfit::tail_of(out, KEPT));
    }
    if !err.is_empty() {
        text = format!("{text}\n{STDERR}\n{}", super::runfit::tail_of(err, KEPT));
    }
    text
}

/// Whether `why` is a command that ran and was killed, not one that never started.
pub(super) fn is_late(why: &str) -> bool {
    why.starts_with(OPENS)
}

/// Whether `why` is a command its task's stop ended, or kept from starting: as the runner said it,
/// or as an agent that takes its results as text was told (`ERROR: …`).
pub fn was_stopped(why: &str) -> bool {
    why.strip_prefix("ERROR: ")
        .unwrap_or(why)
        .starts_with(STOPPED)
}

/// `why` a check has no verdict, for the pane: its first line, then the few lines of the output
/// that name a failure, or else the last ones. Of both streams, stdout's first: a build's warnings
/// on stderr come after the test that hangs, and would stand in its place.
pub(super) fn brief(why: &str) -> String {
    let (head, rest) = why.split_once('\n').unwrap_or((why, ""));
    let all: Vec<&str> = rest.lines().filter(|l| *l != STDERR).collect();
    let all = all.join("\n");
    let mut lines = vec![head];
    if failexcerpt::names_failure(&all) {
        lines.extend(failexcerpt::headline(&all, SHOWN));
        return lines.join("\n");
    }
    let mut streams = rest.split(STDERR);
    let out = useful(streams.next().unwrap_or_default());
    let err = useful(streams.next().unwrap_or_default());
    let from_out = out.len().min(SHOWN - err.len().min(1));
    lines.extend(&out[out.len() - from_out..]);
    lines.extend(&err[err.len().saturating_sub(SHOWN - from_out)..]);
    lines.join("\n")
}

/// The lines of `text` worth reading.
fn useful(text: &str) -> Vec<&str> {
    let lines: Vec<&str> = text.lines().collect();
    let picked = failexcerpt::useful(&lines);
    picked.into_iter().map(|i| lines[i]).collect()
}

#[cfg(test)]
#[path = "runlate_tests.rs"]
mod tests;
