//! Bold is bright: an opt-in that draws bold text in the bright palette.
//!
//! Terminals of the 1980s had no bold face; they showed SGR 1 by lighting the
//! colour instead, and a generation of programs (old `ls` colour schemes,
//! irssi, mutt, many hand-written `PS1`s) still say "bright red" as
//! `ESC[1;31m`. On a terminal that only thickens the glyph that text is the
//! dark slot. Ghostty (`bold-is-bright`), Alacritty
//! (`draw_bold_text_with_bright_colors`), WezTerm (`bold_brightens_ansi_colors`)
//! and iTerm2/Terminal.app ("use bright colors for bold text") all offer the
//! old reading, off by default; so does crew, as `bold_is_bright`.
//!
//! Only the FOREGROUND of a bold cell moves, only from one of the first eight
//! slots, and before the colour is resolved, so a program that redefined the
//! bright slot with OSC 4 still gets its own colour. Bold AND dim (SGR 1;2)
//! stays as it is, as in Alacritty: the dim is the louder request.
use std::sync::atomic::{AtomicBool, Ordering};

use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::Color;

static ON: AtomicBool = AtomicBool::new(false);

/// The `bold_is_bright` setting, pushed in by the app when config loads.
pub fn set(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// Whether bold text is drawn bright right now.
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// The colour a cell's foreground is drawn from: `fg` itself, or its bright
/// twin when `bright` is on and the cell is bold, not dim, in slot 0–7.
pub(crate) fn lift(fg: Color, flags: Flags, bright: bool) -> Color {
    if !bright || flags & Flags::DIM_BOLD != Flags::BOLD {
        return fg;
    }
    match fg {
        Color::Named(n) if (n as usize) < 8 => Color::Named(n.to_bright()),
        Color::Indexed(i) if i < 8 => Color::Indexed(i + 8),
        other => other,
    }
}

#[cfg(test)]
#[path = "boldbright_tests.rs"]
mod tests;
