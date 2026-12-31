//! Routing submitted input to terminal panes: the focused one, or every
//! terminal pane when broadcast (synchronized input) is on.
use std::io::Write;

use crate::app::CrewApp;
use crate::pane::PaneContent;

/// A paste or a dropped path into a terminal pane: bracketed when the program
/// asked for it, snapped to the live bottom. Copy mode reads, so while it is
/// on nothing is written and the view stays; false then.
pub(crate) fn paste_into(t: &mut crate::pane::TermPane, text: &str) -> bool {
    if t.copy.is_some() {
        return false;
    }
    let bytes = crate::session::wrap_paste(text, t.pty.bracketed_paste());
    t.pty.scroll_to_bottom();
    if let Err(e) = t.input.write_all(&bytes).and_then(|_| t.input.flush()) {
        eprintln!("paste write error: {e}");
    }
    true
}

impl CrewApp {
    /// Write `bytes` to terminal panes: the focused one, or — when `all` — every
    /// terminal pane. Each write snaps to the bottom. Returns how many terminals
    /// received it (0 means nothing did, e.g. no shell is open/focused).
    pub(crate) fn write_terminal_targets(&mut self, bytes: &[u8], all: bool) -> usize {
        self.write_each(bytes, all, |_| None)
    }

    /// [`Self::write_terminal_targets`] where a pane may have a form of its
    /// own for the same key: `own` gives it from that pane's modes.
    fn write_each(
        &mut self,
        bytes: &[u8],
        all: bool,
        own: impl Fn(crew_term::InputModes) -> Option<Vec<u8>>,
    ) -> usize {
        // Typing is moving on: a paste held for a confirmation you did not
        // give must not fire later because you pressed Cmd+V for something
        // else entirely.
        self.held_paste.clear();
        let focused = self.focused;
        let mut count = 0;
        for (i, pane) in self.panes.iter_mut().enumerate() {
            if !all && i != focused {
                continue;
            }
            if let PaneContent::Terminal(t) = &mut pane.content {
                // Copy mode reads; a paste or a composed character must not
                // reach the program through it, or snap the view away.
                if t.copy.is_some() {
                    continue;
                }
                t.pty.scroll_to_bottom();
                // Typing invalidates any mouse selection — drop the stale
                // highlight so it doesn't linger painted over fresh output.
                t.pty.sel_clear();
                // Answering is reading: the unread divider ([`crate::unread`])
                // has served its purpose the moment you type into the pane it
                // is drawn in.
                t.read_at = t.pty.shell_lines();
                let own = own(t.pty.input_modes());
                let bytes = own.as_deref().unwrap_or(bytes);
                if let Err(e) = t.input.write_all(bytes).and_then(|_| t.input.flush()) {
                    eprintln!("terminal write error: {e}");
                } else {
                    count += 1;
                }
            }
        }
        count
    }

    /// The bytes of one `key` event. A program may ask to hear Shift itself
    /// (kitty's "all keys"); that report is not typing, so the view, the
    /// selection and a held paste stay: Shift is how a selection is extended.
    /// Synchronized typing sends no such reports, so it is the focused pane's.
    ///
    /// `own` is the key as xterm's modifyOtherKeys has it for a pane whose
    /// program asked (`otherkeys`), each pane by its own level: a vim that was
    /// told it is on no longer takes the control byte for a Ctrl map, and the
    /// shell beside it under `/broadcast` never asked.
    pub(crate) fn write_key(
        &mut self,
        key: &winit::keyboard::Key,
        bytes: &[u8],
        own: impl Fn(crew_term::InputModes) -> Option<Vec<u8>>,
    ) {
        if !crate::pointerhide::is_modifier(key) {
            self.write_each(bytes, self.broadcast, own);
            return;
        }
        let pane = self.panes.get_mut(self.focused).map(|p| &mut p.content);
        if let Some(PaneContent::Terminal(t)) = pane {
            if t.copy.is_none() {
                let _ = t.input.write_all(bytes).and_then(|_| t.input.flush());
            }
        }
    }

    /// Keystrokes typed while a terminal pane is focused: honors `/broadcast`
    /// (synchronized typing). The input bar does NOT come through here — its
    /// routing never consults the mode.
    pub(crate) fn write_to_terminals(&mut self, bytes: &[u8]) -> usize {
        let all = self.broadcast;
        self.write_terminal_targets(bytes, all)
    }
}

#[cfg(all(test, unix))]
#[path = "termwrite_tests.rs"]
mod tests;
