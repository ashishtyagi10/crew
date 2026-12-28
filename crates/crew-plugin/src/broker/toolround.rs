//! How a relay turn's answer ends, whatever ran it: the line under an answer
//! a failure or a stop cut short, the checklist's last word, and the note
//! under an answer that still holds a call nobody ran — both said by the
//! harness for a turn it ran, and here again, once, where the thread ends.
//! The tool rounds themselves are the harness's (`hopturn`).
use super::toolcall::ToolRunner;

/// How the line under an answer a failed call cut short opens.
const NEXT_FAILED: &str = "stopped \u{2014} the model's next reply failed: ";

/// How the line under an answer a stop cut short opens; the count follows.
const STOPPED: &str = "stopped \u{2014} ";

/// The answer of a turn whose next model call failed after a tool round:
/// `before`, the text above the calls just run (empty when the harness kept
/// none), and a line saying why it stopped. It used to return the whole
/// reply, so its raw `@tool` line became the answer the user read.
pub(super) fn failed_answer(before: &str, why: &str) -> String {
    // One line, whatever the provider's body looked like: `cut_short` reads it back as one.
    let why = why.split_whitespace().collect::<Vec<_>>().join(" ");
    let note = format!("{NEXT_FAILED}{why}");
    match before.trim() {
        "" => note,
        kept => format!("{kept}\n\n{note}"),
    }
}

/// The answer of a turn stopped between tool rounds (`/stop`): `before`, the
/// text the agent wrote above the calls it asked for last, and a line saying
/// how far the turn got. The stop used to wait out every round left, each a
/// whole model call; the note is what tells the reader the answer is partial.
pub(super) fn stopped_answer(before: &str, calls: u32) -> String {
    let s = if calls == 1 { "" } else { "s" };
    let note = format!("{STOPPED}{calls} tool call{s} made");
    match before.trim() {
        "" => note,
        kept => format!("{kept}\n\n{note}"),
    }
}

/// Whether `answer` is one [`failed_answer`] or [`stopped_answer`] wrote: what an agent had said
/// when its turn was cut short, not an answer to the request. For a reader that has only the
/// text, as `crew exec` does: "Now let me run the tests:" over a refused call was printed as
/// the answer, exit 0, for an edit nobody had tested (live, 2026-12-28).
///
/// Only the last line counts, under crew's own notes (the checklist's can follow it), so an
/// answer that quotes the words on the way to its own end is still an answer.
pub fn cut_short(answer: &str) -> bool {
    let own = |l: &&str| !l.trim().is_empty() && !crew_hive::tools::is_note(l);
    let Some(last) = answer.lines().rev().find(own) else {
        return false;
    };
    let made = |l: &str| {
        let (n, rest) = l.split_once(' ')?;
        n.parse::<u32>().ok()?;
        Some(matches!(rest, "tool call made" | "tool calls made"))
    };
    last.starts_with(NEXT_FAILED)
        || last
            .strip_prefix(STOPPED)
            .and_then(made)
            .unwrap_or_default()
}

/// A turn's final answer as the user reads it: with one line under it naming
/// what the task's checklist left undone (`crew_hive::tools::todo`), so a
/// step the agent skipped is not hidden behind an answer that says done. The
/// answer as written when the task kept no list or finished it.
///
/// And beside it smith's line for any call the answer still held, lifted
/// out of it (`crew_hive::tools::not_run`, the harness lifts its own first):
/// the relay says that line as smith's row (`Usage::not_run`).
///
/// And the model's own closing `Unsure:` line (`unsure`), lifted after the stuck
/// calls and before the checklist's line lands under it, as the third part: smith's
/// `? unsure:` row.
pub(super) fn finished(
    runner: Option<&dyn ToolRunner>,
    answer: String,
) -> (String, String, String) {
    // A stuck `@tool` fence comes out first, or the `Unsure:` line above it is never last.
    let (answer, note) = crew_hive::tools::not_run(&answer);
    let (answer, unsure) = super::unsure::split_unsure(&answer);
    let unsure = unsure.map(|u| super::unsure::row(&u)).unwrap_or_default();
    let answer = crew_hive::tools::todo::finished(answer, runner.and_then(|r| r.checklist()));
    (answer, note.unwrap_or_default(), unsure)
}

#[cfg(test)]
#[path = "toolround_cut_tests.rs"]
mod cut_tests;
#[cfg(test)]
#[path = "toolround_tests.rs"]
mod tests;
