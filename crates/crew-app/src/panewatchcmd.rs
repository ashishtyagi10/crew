//! The command edges of [`crate::panewatch`]: which spans started or
//! finished since the memo, and how a `crew pane run` ended. Split for the
//! line cap.
use crate::pane::{Pane, PaneContent};
use crate::paneevents::{clean, Kind};
use crate::panewatch::Seen;

/// Wait this long after a command's span closes for the shell's `D` (its
/// exit code), which can land just after the poll saw the prompt return.
pub(crate) const CODE_GRACE_MS: u64 = 500;

/// Command spans that started or finished since the memo, oldest first. A
/// span finishes once it has a code, a later span, or [`CODE_GRACE_MS`].
pub(crate) fn commands(p: &Pane, s: &mut Seen, mono: u64, out: &mut Vec<(u32, Kind)>) {
    let Some(spans) = spans(p) else { return };
    let last = spans.0.last().map(|l| l.at_ms);
    let done = s.span_done;
    for span in spans.0.iter().filter(|x| x.at_ms > done) {
        let cmd = clean(span.line.as_deref().unwrap_or(&span.name));
        if span.at_ms > s.span_started {
            out.push((p.uid, Kind::CommandStarted { cmd: cmd.clone() }));
            s.span_started = span.at_ms;
        }
        let waited = span
            .done_ms
            .is_some_and(|d| mono.saturating_sub(d) >= CODE_GRACE_MS);
        let ready =
            span.to.is_some() && (span.exit.is_some() || Some(span.at_ms) != last || waited);
        if !ready {
            break;
        }
        out.push((
            p.uid,
            Kind::CommandFinished {
                cmd: Some(cmd),
                code: span.exit,
            },
        ));
        s.span_done = span.at_ms;
    }
}

pub(crate) fn spans(p: &Pane) -> Option<&crate::cmdspan::Spans> {
    match &p.content {
        PaneContent::Terminal(t) => Some(&t.spans),
        _ => None,
    }
}

/// The code of a `crew pane run` that ended in this pane.
pub(crate) fn run_ended(p: &mut Pane) -> Option<Option<i32>> {
    match &mut p.content {
        PaneContent::Terminal(t) => match t.pty.run_state()? {
            crew_term::RunState::Ended(code) => Some(code),
            crew_term::RunState::Running => None,
        },
        _ => None,
    }
}

#[cfg(all(test, unix))]
#[path = "panewatchcmd_tests.rs"]
mod tests;
