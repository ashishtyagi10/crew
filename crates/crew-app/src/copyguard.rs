//! What ends copy mode without the user asking, and what keeps it honest.
//!
//! The caret and the selection's anchor are absolute lines in the buffer as it
//! was when they were put there. A few things make those numbers mean
//! something else, and then a `y` would copy text nobody was looking at: the
//! program switching to or from the alternate screen, a resize that changes
//! the width (the text reflows), the scrollback being cleared (`ESC[3J`), and
//! the program ending. Those end the mode, with a note. A press in the pane
//! ends it too, before the click does anything: a click's own selection would
//! otherwise replace copy mode's under it.
//!
//! Output that merely pushes old lines out of a full scrollback does not end
//! it: the caret is held inside the buffer instead ([`CopyMode::clamp`]).
use crate::app::CrewApp;
use crate::copymode::CopyMode;
use crate::pane::{PaneContent, TermPane};
use crew_term::PtyTerm;

/// The facts about the buffer copy mode's absolute lines depend on, as of the
/// last frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Base {
    pub alt: bool,
    pub cols: u16,
    pub rows: u16,
    /// Lines in the scrollback. Output at a full scrollback leaves it as it
    /// is (the oldest lines go as new ones come), so it only drops when the
    /// program clears it.
    pub hist: usize,
}

impl Base {
    pub(crate) fn of(pty: &PtyTerm) -> Self {
        Self {
            alt: pty.input_modes().alt_screen,
            cols: pty.copy_cols(),
            rows: (pty.copy_span().1 + 1) as u16,
            hist: pty.history_lines(),
        }
    }
}

/// Why copy mode, last seen at `then`, cannot go on at `now`; `None` when it
/// can. A taller window pulls scrollback lines onto the screen, which is no
/// loss, so the history is only compared while the height is the same.
pub(crate) fn why_ended(then: Base, now: Base, exited: bool) -> Option<&'static str> {
    let cleared = then.rows == now.rows && now.hist < then.hist;
    let broken = exited || then.alt != now.alt || then.cols != now.cols || cleared;
    broken.then_some("copy mode ended \u{2014} screen changed")
}

/// Whether a terminal's mouse and wheel stay crew's: in copy mode nothing is
/// reported to the program and the wheel scrolls the scrollback here.
pub(crate) fn mouse_is_local(t: &TermPane) -> bool {
    t.copy.is_some()
}

impl CrewApp {
    /// Once per frame, before it is built: end copy mode on any pane whose
    /// buffer no longer fits its caret, and hold the caret inside the buffer
    /// on the rest (their scrollback may have dropped its line).
    pub(crate) fn copy_mode_check(&mut self) {
        let mut ended = None;
        for p in self.panes.iter_mut() {
            let PaneContent::Terminal(t) = &mut p.content else {
                continue;
            };
            let Some(m) = t.copy.as_mut() else { continue };
            let now = Base::of(&t.pty);
            match why_ended(m.base, now, t.pty.exited()) {
                Some(why) => {
                    t.copy = None;
                    CopyMode::leave(&mut t.pty);
                    ended = Some(why);
                }
                None => {
                    m.base = now;
                    m.clamp(&t.pty);
                }
            }
        }
        if let Some(why) = ended {
            self.set_status(why);
        }
    }

    /// A press over a terminal pane in copy mode ends the mode, no yank.
    pub(crate) fn copy_mode_press(&mut self) {
        if let Some(i) = self.pane_at_cursor() {
            self.copy_mode_press_on(i);
        }
    }

    pub(crate) fn copy_mode_press_on(&mut self, i: usize) {
        let Some(PaneContent::Terminal(t)) = self.panes.get_mut(i).map(|p| &mut p.content) else {
            return;
        };
        if t.copy.take().is_some() {
            CopyMode::leave(&mut t.pty);
            self.set_status("copy mode ended");
            self.redraw();
        }
    }
}
