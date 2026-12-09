//! Semantic prompt marks (OSC 133), drained on the READ tick rather than the
//! once-a-second process poll: the whole reason to listen for these is that
//! they are exact, and a second of slack would put the boundary back where
//! polling already had it. Split from `poll.rs` for the line cap.
use crate::pane::TermPane;
use crate::paneevents::Kind;

/// Apply every mark pane `uid`'s shell sent since the last read; a command
/// it finished that the poll never saw is queued in `notes` for the events.
/// Then the program status changes ([`crate::statusnotify::drain`]), whose
/// toast is returned.
pub(crate) fn drain(
    t: &mut TermPane,
    uid: u32,
    notes: &mut Vec<(u32, Kind)>,
) -> Option<(crate::notify::NotifyKind, String)> {
    for mark in t.pty.take_shell() {
        let at = t.pty.lines_seen();
        let ms = crate::anim::now_ms();
        match mark {
            crew_term::ShellMark::Done(code) => {
                crate::paneevents::done_mark(t, code, (at, ms), uid, notes)
            }
            // A prompt being drawn means whatever was running is over,
            // whether or not the shell said `D`.
            crew_term::ShellMark::Prompt => t.prompt_back(at, ms),
            // `C` is where output begins. It cannot open the span (only the
            // poll knows the NAME), but it says which `D` belongs to a span
            // and which to a command too fast to have one (`cmdexit`).
            crew_term::ShellMark::OutputStart => t.spans.output_started(ms),
        }
    }
    crate::statusnotify::drain(t, uid, notes)
}
