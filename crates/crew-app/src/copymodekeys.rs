//! The keys of copy mode, and the chord that opens it. While it is on it owns
//! the keyboard exactly as the find bar does (`termfindkeys`): every key that
//! is not a crew chord is copy mode's, so nothing typed in it reaches the
//! program in the pane. Letters it has no use for are eaten rather than
//! passed, because `x` or `d` reaching a shell in a mode that looks like
//! reading is how a line gets deleted.
use crate::app::CrewApp;
use crate::copyact::{act, Act};
use crate::copymode::CopyMode;
use crate::pane::{PaneContent, TermPane};
use winit::keyboard::{Key, ModifiersState};

impl CrewApp {
    /// The focused pane's terminal and rows when copy mode is on in it and
    /// the keys are not somewhere else (the input bar, the nav list).
    fn copy_term(&mut self) -> Option<(&mut TermPane, u16)> {
        if self.input.focused || self.nav_has_keys() {
            return None;
        }
        let p = self.panes.get_mut(self.focused)?;
        let rows = p.grid.rows;
        match &mut p.content {
            PaneContent::Terminal(t) if t.copy.is_some() => Some((t, rows)),
            _ => None,
        }
    }

    /// Whether the focused pane is a terminal in copy mode.
    pub(crate) fn copy_mode_on(&self) -> bool {
        let pane = self.panes.get(self.focused).map(|p| &p.content);
        matches!(pane, Some(PaneContent::Terminal(t)) if t.copy.is_some()) && !self.input.focused
    }

    /// Cmd+Shift+X (Alt+\ off a Mac): copy mode on the focused terminal, or
    /// off again when it is already on. On any other pane it only says so.
    pub(crate) fn copy_mode_toggle(&mut self) {
        let pane = self.panes.get_mut(self.focused);
        let Some((PaneContent::Terminal(t), rows)) = pane.map(|p| (&mut p.content, p.grid.rows))
        else {
            return self.set_status("copy mode: focus a terminal pane");
        };
        match t.copy.take() {
            Some(_) => CopyMode::leave(&mut t.pty),
            None => {
                // One modal at a time, as the find bar and hint mode are.
                t.find = None;
                t.copy = Some(CopyMode::enter(&mut t.pty, rows));
                self.input.focused = false;
            }
        }
        self.redraw();
    }

    /// Copy mode ends on a pane that no longer has the keys, so it cannot
    /// sit swallowing nothing under a selection nobody can extend.
    fn close_copy_off_focus(&mut self) {
        let (focused, bar) = (self.focused, self.input.focused);
        for (i, p) in self.panes.iter_mut().enumerate() {
            if let PaneContent::Terminal(t) = &mut p.content {
                if t.copy.is_some() && (i != focused || bar) {
                    t.copy = None;
                    CopyMode::leave(&mut t.pty);
                }
            }
        }
    }

    /// While copy mode is on, every key that is not a crew chord is its.
    /// True when the key was consumed.
    pub(crate) fn copy_mode_key(
        &mut self,
        event: &winit::event::KeyEvent,
        mods: ModifiersState,
    ) -> bool {
        self.copy_mode_event(&event.logical_key, event.state.is_pressed(), mods)
    }

    /// [`CrewApp::copy_mode_key`] over the parts of a key press, which tests
    /// can build (a winit `KeyEvent` they cannot).
    pub(crate) fn copy_mode_event(
        &mut self,
        key: &Key,
        pressed: bool,
        mods: ModifiersState,
    ) -> bool {
        self.close_copy_off_focus();
        if self.copy_term().is_none() {
            return false;
        }
        // Chords stay crew's (Cmd+C copies the selection, Cmd+W closes), and
        // so do the keys that walk panes and scroll, as in the find bar.
        if crate::ctrlchord::cmd_held(mods, cfg!(target_os = "macos"))
            || crate::termfindkeys::passes_through(key, mods)
        {
            return false;
        }
        if pressed {
            match act(key, mods.control_key()) {
                Act::Exit => self.copy_mode_toggle(),
                Act::Yank => self.copy_mode_yank(),
                Act::Move(m) => self.copy_mode_apply(|c, p, r| c.go(p, r, m)),
                Act::Select(k) => self.copy_mode_apply(|c, p, _| c.select(p, k)),
                Act::Other => {}
            }
            self.redraw();
        }
        true
    }

    fn copy_mode_apply(&mut self, f: impl FnOnce(&mut CopyMode, &mut crew_term::PtyTerm, u16)) {
        if let Some((t, rows)) = self.copy_term() {
            if let Some(mut m) = t.copy.take() {
                f(&mut m, &mut t.pty, rows);
                t.copy = Some(m);
            }
        }
    }

    /// `y` onto the system clipboard.
    fn copy_mode_yank(&mut self) {
        self.copy_mode_yank_to(&mut |text| {
            arboard::Clipboard::new().is_ok_and(|mut cb| cb.set_text(text).is_ok())
        });
    }

    /// `y`: the selection goes to `put` (the clipboard; a parameter so tests
    /// never touch the real one), the status says how much, and copy mode
    /// ends. With nothing selected it says so and stays, since leaving would
    /// throw away a caret the user just walked to.
    pub(crate) fn copy_mode_yank_to(&mut self, put: &mut dyn FnMut(String) -> bool) {
        let Some((t, _)) = self.copy_term() else {
            return;
        };
        let Some(text) = t.pty.sel_text() else {
            return self.set_status("nothing selected \u{2014} v starts a selection");
        };
        let lines = text.lines().count();
        match put(text) {
            true => {
                t.copy = None;
                CopyMode::leave(&mut t.pty);
                self.set_status(crate::wording::copied(lines, ""));
            }
            false => self.set_status("clipboard unavailable"),
        }
    }
}

#[cfg(all(test, unix))]
#[path = "copymodekeys_tests.rs"]
mod tests;

#[cfg(all(test, unix))]
#[path = "copymodeyank_tests.rs"]
mod yank_tests;

#[cfg(all(test, unix))]
#[path = "copyguard_tests.rs"]
mod guard_tests;
