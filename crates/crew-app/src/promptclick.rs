//! Option-click on the command line you are typing puts the shell's cursor there (macOS).
//!
//! The press is Option+drag's too — a block selection — so the click is answered on RELEASE,
//! and only when the pointer never left the cell it went down on. crew-term says how many
//! arrow presses lie between the cursor and the cell (`PtyTerm::prompt_click`: only on the
//! live input after the prompt's OSC 133 `B` mark); they are sent as the keyboard would send
//! them. A program that asked for the mouse was handed the press already (`mouseroute`).
//!
//! macOS only: on Windows and Linux Alt+Click opens a URL or file (`docs/plan/window-keys.md`).
use crate::app::CrewApp;
use crate::pane::PaneContent;

/// The most presses one click sends: a pasted wall of text is not worth a flood.
const MAX: u64 = 2000;

/// The bytes for `n` arrow presses (negative: Left), in the encoding the program asked for
/// (application cursor keys, DECCKM, send `ESC O`).
pub(crate) fn arrows(n: i64, app_cursor: bool) -> Vec<u8> {
    let key: &[u8] = match (n < 0, app_cursor) {
        (true, false) => b"\x1b[D",
        (false, false) => b"\x1b[C",
        (true, true) => b"\x1bOD",
        (false, true) => b"\x1bOC",
    };
    key.repeat(n.unsigned_abs().min(MAX) as usize)
}

/// Whether the modifiers held mean "move the cursor here": Option alone, on a Mac.
pub(crate) fn wants(mods: winit::keyboard::ModifiersState) -> bool {
    use winit::keyboard::ModifiersState as M;
    cfg!(target_os = "macos") && mods == M::ALT
}

impl CrewApp {
    /// A stationary Option-click at viewport cell `at` of pane `i` let go: move the shell's
    /// cursor there. False when it was not on the command line being typed.
    pub(crate) fn prompt_click(&mut self, i: usize, at: (u16, u16)) -> bool {
        if !wants(self.mods.state()) {
            return false;
        }
        let Some(PaneContent::Terminal(t)) = self.panes.get(i).map(|p| &p.content) else {
            return false;
        };
        if crate::copyguard::mouse_is_local(t) || t.pty.input_modes().mouse {
            return false;
        }
        let Some(n) = t.pty.prompt_click(at.0, at.1).filter(|&n| n != 0) else {
            return false;
        };
        let bytes = arrows(n, t.pty.input_modes().app_cursor);
        crate::scroll::forward_to_program(&mut self.panes[i], &bytes);
        true
    }
}

#[cfg(test)]
#[path = "promptclick_tests.rs"]
mod tests;
