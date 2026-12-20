//! A password prompt turns on Secure Keyboard Entry; the prompt ending turns it off.
//!
//! `sudo`, `ssh` and `read -s` read a line with echo off, and until now any app with a key event
//! tap (a keylogger, a text expander) could read that password as it was typed into crew.
//! Terminal.app and iTerm2 offer Secure Keyboard Entry; Ghostty turns it on by itself
//! (`macos-auto-secure-input`) when the pty reads a password. crew does the same: while its
//! window has focus and the FOCUSED pane's program reads a password (`PtyTerm::reads_password`:
//! line mode, echo off), crew holds macOS secure event input. Checked on every poll tick (`POLL_MS`, so a
//! `read -s -p` that prints its prompt BEFORE turning echo off is caught before the first key, with
//! no output to wake a frame) and on every focus edge, one `tcgetattr` on one pane; only an edge calls the OS, because the system counts
//! enables and disables and an unbalanced pair would leave it on for every app. Losing focus lets
//! it go, so other apps' hotkeys work while crew is in the background.
use crate::app::CrewApp;
use crate::pane::PaneContent;

/// Hold secure input only while crew has the focus (`None` counts, as `win_focus` says) and the
/// focused pane reads a password.
pub(crate) fn wanted(win_focus: Option<bool>, reads_password: bool) -> bool {
    win_focus != Some(false) && reads_password
}

impl CrewApp {
    /// Bring the hold in line with what the focused pane is doing now. Only an edge calls the OS.
    pub(crate) fn secure_input_check(&mut self) {
        let reads = match self.panes.get(self.focused).map(|p| &p.content) {
            Some(PaneContent::Terminal(t)) => t.pty.reads_password(),
            _ => false,
        };
        let want = wanted(self.win_focus, reads);
        if want == self.secure_input {
            return;
        }
        self.secure_input = want;
        platform(want);
        // The card's `secure` badge follows the hold, and a password read wakes no frame itself.
        self.redraw();
    }

    /// The pane whose card says `secure`: the focused one, while the hold is on. The one
    /// reading the draw takes, so the badge can only say what `secure_input_check` decided.
    pub(crate) fn secure_pane(&self) -> Option<usize> {
        self.secure_input.then_some(self.focused)
    }
}

/// Enable or disable macOS secure event input (Carbon's HIToolbox; the call Terminal.app's
/// Secure Keyboard Entry and Ghostty make). Tests count the calls instead of making them.
#[cfg(all(target_os = "macos", not(test)))]
fn platform(on: bool) {
    #[link(name = "Carbon", kind = "framework")]
    extern "C" {
        fn EnableSecureEventInput() -> i32;
        fn DisableSecureEventInput() -> i32;
    }
    // SAFETY: both take no arguments and only adjust the process's secure-input count; the
    // caller makes them in pairs (edges only).
    unsafe {
        if on {
            EnableSecureEventInput();
        } else {
            DisableSecureEventInput();
        }
    }
}

#[cfg(test)]
thread_local! {
    /// Every `platform` call a test made, in order.
    pub(crate) static CALLS: std::cell::RefCell<Vec<bool>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
fn platform(on: bool) {
    CALLS.with(|c| c.borrow_mut().push(on));
}

/// Elsewhere there is no system-wide secure input to hold.
#[cfg(all(not(target_os = "macos"), not(test)))]
fn platform(_on: bool) {}

// Unix-only: the tests drive a real `/bin/sh` pane (`pointer::prog::app_tests`).
#[cfg(all(test, unix))]
#[path = "secureinput_tests.rs"]
mod tests;
