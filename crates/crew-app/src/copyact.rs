//! Which copy-mode action a key is: the vi keys, as a pure map so every one is
//! testable without a window.
use crate::copymotion::{Kind, Motion};
use crew_term::CopySel;
use winit::keyboard::{Key, NamedKey};

/// What one key asks of copy mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    Move(Motion),
    Select(Kind),
    Yank,
    Exit,
    /// Any other key: eaten.
    Other,
}

/// The vi key for `key`: `ctrl` is the Ctrl modifier, which names its letter.
pub(crate) fn act(key: &Key, ctrl: bool) -> Act {
    use Motion::*;
    let named = |m| Act::Move(m);
    match key {
        Key::Named(NamedKey::Escape) => Act::Exit,
        Key::Named(NamedKey::ArrowLeft) => named(Left),
        Key::Named(NamedKey::ArrowRight) => named(Right),
        Key::Named(NamedKey::ArrowUp) => named(Up),
        Key::Named(NamedKey::ArrowDown) => named(Down),
        Key::Named(NamedKey::PageUp) => named(HalfUp),
        Key::Named(NamedKey::PageDown) => named(HalfDown),
        Key::Character(s) => {
            let mut cs = s.chars();
            let (Some(c), None) = (cs.next(), cs.next()) else {
                return Act::Other;
            };
            // Some platforms hand Ctrl+letter over as the control character.
            let c = match c as u32 {
                n @ 1..=26 if ctrl => char::from(b'a' + n as u8 - 1),
                _ => c,
            };
            match (ctrl, c) {
                (true, 'u') => named(HalfUp),
                (true, 'd') => named(HalfDown),
                (true, 'v') => Act::Select(CopySel::Block),
                (true, _) => Act::Other,
                (_, 'h') => named(Left),
                (_, 'l') => named(Right),
                (_, 'k') => named(Up),
                (_, 'j') => named(Down),
                (_, 'w') => named(WordNext),
                (_, 'b') => named(WordBack),
                (_, 'e') => named(WordEnd),
                (_, '0') => named(LineStart),
                (_, '^') => named(LineFirstInk),
                (_, '$') => named(LineEnd),
                (_, 'g') => named(Top),
                (_, 'G') => named(Bottom),
                (_, 'H') => named(ScreenTop),
                (_, 'M') => named(ScreenMid),
                (_, 'L') => named(ScreenBottom),
                (_, 'v') => Act::Select(CopySel::Char),
                (_, 'V') => Act::Select(CopySel::Line),
                (_, 'y') => Act::Yank,
                (_, 'q') => Act::Exit,
                _ => Act::Other,
            }
        }
        _ => Act::Other,
    }
}

#[cfg(test)]
#[path = "copyact_tests.rs"]
mod tests;
