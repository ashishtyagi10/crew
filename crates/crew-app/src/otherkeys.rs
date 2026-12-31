//! xterm's modifyOtherKeys: the keys a program that sent `CSI > 4 ; n m` gets
//! as `CSI 27 ; mods ; code ~`.
//!
//! vim (whenever `TERM` starts with `xterm`), tmux with `extended-keys` on and
//! emacs ask this way and do not speak the kitty protocol (`keykitty`). crew
//! ignored the request: in vim Ctrl+I was Tab, and a map on Ctrl+Enter,
//! Ctrl+; or Ctrl+Shift+A never fired. crew-term keeps the level
//! (`InputModes::other_keys`). Reference: invisible-island.net/xterm/modified-keys.html.
//!
//! - Level 2: every key held with Ctrl or Alt, the text keys, Space, Enter,
//!   Tab and Esc, and Shift with Enter or Esc.
//! - Level 1: only what has no legacy form. Ctrl+letter stays its control
//!   byte and Alt+key its `ESC` prefix, which emacs binds; Ctrl+1, Ctrl+; and
//!   Shift or Ctrl with Enter or Tab are encoded.
//!
//! Unlike the kitty form the code is the SHIFTED character's: Ctrl+Shift+A is
//! `27;6;65`. Four things differ from xterm on purpose. Shift alone never
//! touches typed text, so a capital or a Shift+Space in fast prose stays
//! text; Shift+Tab stays `CSI Z`, which every program reads as such;
//! Backspace keeps its byte (vim types `^_` for `27;5;127`); and level 1
//! leaves Alt alone and Ctrl+letter its control byte with Shift or Alt too
//! (xterm encodes Ctrl+Shift+A there). Arrows and function keys are
//! `keyenc`'s at any level.
use crate::keyenc::Mods;
use crate::keykitty::{armed, is_altgr, meta_alt, param, printable};
use crew_term::InputModes;
use winit::event::KeyEvent;
use winit::keyboard::{Key, NamedKey};

/// The level keys are encoded at: 0 while a kitty flag is on (that protocol
/// wins, as in every terminal with both) and under `/broadcast`, whose bytes
/// reach programs that never asked.
fn level(modes: InputModes, broadcast: bool) -> u8 {
    match modes.kitty_flags == 0 && armed(modes.other_keys > 0, broadcast) {
        true => modes.other_keys,
        false => 0,
    }
}

/// The code of a named key, or `None` where its legacy bytes stand.
fn named(n: NamedKey, m: Mods, level: u8) -> Option<u32> {
    use NamedKey::*;
    let alt_only = m.alt && !m.ctrl && !m.shift;
    let shift_only = m.shift && !m.ctrl && !m.alt;
    match n {
        Enter if level > 1 || !alt_only => Some(13),
        Tab if !shift_only && (level > 1 || !alt_only) => Some(9),
        Escape if level > 1 => Some(27),
        Space if level > 1 && !shift_only => Some(32),
        _ => None,
    }
}

/// The character a text key stands for with Shift applied. `own` is the
/// logical key. On a Mac Option composes it (`˘` for Option+Shift+.), so
/// there only a letter's capital is known, as in `altmeta`.
fn shifted(own: &str, bare: &str, m: Mods, mac: bool) -> Option<char> {
    let one = |s: &str| {
        let mut cs = s.chars();
        cs.next().filter(|c| cs.next().is_none() && !c.is_control())
    };
    let b = one(bare)?;
    if !m.shift {
        return b.to_lowercase().next();
    }
    if b.is_alphabetic() {
        return b.to_uppercase().next();
    }
    match mac && m.alt && !m.ctrl {
        true => None,
        false => one(own),
    }
}

/// The bytes for a key at `level`: `logical` as pressed, `bare` without its
/// modifiers, `typed` the text it produced. `None` leaves it to the legacy
/// path.
pub(crate) fn encode(
    logical: &Key,
    bare: &Key,
    typed: Option<&str>,
    m: Mods,
    level: u8,
    mac: bool,
    option_as_meta: bool,
) -> Option<Vec<u8>> {
    if level == 0 {
        return None;
    }
    let (code, m) = match (logical, bare) {
        (Key::Named(n), _) => {
            // Option is a typing key on a Mac for Space alone, as in `keykitty`.
            let m = match n {
                NamedKey::Space => meta_alt(m, mac, option_as_meta),
                _ => m,
            };
            (named(*n, m, level)?, m)
        }
        (Key::Character(own), Key::Character(bare)) => {
            let typed = typed.filter(|t| printable(t)).unwrap_or(own);
            if is_altgr(typed, bare, m, mac) {
                return None;
            }
            let m = meta_alt(m, mac, option_as_meta);
            if !m.ctrl && !m.alt {
                return None;
            }
            let c = shifted(own, bare, m, mac)?;
            let legacy = !m.ctrl || crate::session::ctrl_byte(c).is_some();
            if level == 1 && legacy {
                return None;
            }
            (u32::from(c), m)
        }
        _ => return None,
    };
    let p = param(m);
    (p > 1).then(|| format!("\x1b[27;{p};{code}~").into_bytes())
}

/// [`encode`] for a chord already parsed into keys (`panekeys`).
pub(crate) fn chord(
    key: &Key,
    bare: &Key,
    typed: Option<&str>,
    m: Mods,
    modes: InputModes,
) -> Option<Vec<u8>> {
    // Alt in a chord is spelled out by its author: Meta, never a typing key
    // and never half of AltGr. That is a Mac with Option as Meta.
    encode(key, bare, typed, m, level(modes, false), true, true)
}

/// [`encode`] for a winit key press.
pub(crate) fn key_event(
    event: &KeyEvent,
    m: Mods,
    modes: InputModes,
    broadcast: bool,
    option_as_meta: bool,
) -> Option<Vec<u8>> {
    use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
    let level = level(modes, broadcast);
    if level == 0 || !event.state.is_pressed() {
        return None;
    }
    let bare = event.key_without_modifiers();
    let typed = event.text.as_deref();
    let mac = cfg!(target_os = "macos");
    encode(
        &event.logical_key,
        &bare,
        typed,
        m,
        level,
        mac,
        option_as_meta,
    )
}

#[cfg(test)]
#[path = "otherkeys_tests.rs"]
mod tests;
