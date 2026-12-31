//! `crew pane keys`: key names to the bytes the pane's program reads.
//!
//! A name is `[mod+]…key`: modifiers `ctrl`, `shift`, `alt` (`opt`, `meta`),
//! then a named key (`enter`, `esc`, `tab`, `space`, `backspace`, `delete`,
//! `insert`, `up`, `down`, `left`, `right`, `home`, `end`, `pgup`, `pgdn`,
//! `f1`…`f12`) or one character. The bytes come from the encoders a real key
//! press goes through: kitty's when the program turned that protocol on, else
//! the legacy ones honouring DECCKM and the alternate screen. So `ctrl+c` sends
//! what pressing it would.
use crew_term::InputModes;
use winit::keyboard::{Key, NamedKey, SmolStr};

use crate::keyenc::Mods;

/// One parsed key: what is pressed, and the modifiers held.
#[derive(Debug, PartialEq)]
pub(crate) struct Chord {
    key: Key,
    mods: Mods,
}

/// The named keys, by every spelling accepted.
const NAMES: &[(&str, NamedKey)] = &[
    ("enter", NamedKey::Enter),
    ("return", NamedKey::Enter),
    ("esc", NamedKey::Escape),
    ("escape", NamedKey::Escape),
    ("tab", NamedKey::Tab),
    ("space", NamedKey::Space),
    ("backspace", NamedKey::Backspace),
    ("bs", NamedKey::Backspace),
    ("delete", NamedKey::Delete),
    ("del", NamedKey::Delete),
    ("insert", NamedKey::Insert),
    ("up", NamedKey::ArrowUp),
    ("down", NamedKey::ArrowDown),
    ("left", NamedKey::ArrowLeft),
    ("right", NamedKey::ArrowRight),
    ("home", NamedKey::Home),
    ("end", NamedKey::End),
    ("pgup", NamedKey::PageUp),
    ("pageup", NamedKey::PageUp),
    ("pgdn", NamedKey::PageDown),
    ("pagedown", NamedKey::PageDown),
];

const FKEYS: [NamedKey; 12] = [
    NamedKey::F1,
    NamedKey::F2,
    NamedKey::F3,
    NamedKey::F4,
    NamedKey::F5,
    NamedKey::F6,
    NamedKey::F7,
    NamedKey::F8,
    NamedKey::F9,
    NamedKey::F10,
    NamedKey::F11,
    NamedKey::F12,
];

/// Parse one key name, or say what is wrong with it.
pub(crate) fn parse(name: &str) -> Result<Chord, String> {
    let lower = name.to_ascii_lowercase();
    // `ctrl++` is Ctrl and the `+` key: the last `+` before an empty tail.
    let (mods_part, key) = match lower.strip_suffix("++") {
        Some(head) => (head, "+"),
        None if lower == "+" => ("", "+"),
        None => lower.rsplit_once('+').unwrap_or(("", lower.as_str())),
    };
    let mut mods = Mods::default();
    for m in mods_part.split('+').filter(|m| !m.is_empty()) {
        match m {
            "ctrl" | "control" => mods.ctrl = true,
            "shift" => mods.shift = true,
            "alt" | "opt" | "option" | "meta" => mods.alt = true,
            _ => return Err(format!("unknown modifier `{m}` in `{name}`")),
        }
    }
    let named = NAMES.iter().find(|(n, _)| *n == key).map(|(_, k)| *k);
    let fkey = key
        .strip_prefix('f')
        .and_then(|n| n.parse::<usize>().ok())
        .and_then(|n| FKEYS.get(n.wrapping_sub(1)).copied());
    let key = match (named.or(fkey), key.chars().count()) {
        (Some(n), _) => Key::Named(n),
        (None, 1) => {
            // The character as typed in `name`, so `A` stays upper case.
            let typed = name.chars().last().unwrap_or_default();
            let c = if mods.shift {
                typed.to_ascii_uppercase()
            } else {
                typed
            };
            Key::Character(SmolStr::new(c.to_string()))
        }
        _ => return Err(format!("unknown key `{key}` in `{name}`")),
    };
    Ok(Chord { key, mods })
}

/// The bytes `chord` sends a program in `modes`.
pub(crate) fn bytes(chord: &Chord, modes: InputModes) -> Vec<u8> {
    let m = chord.mods;
    let typed = match &chord.key {
        Key::Character(s) => Some(s.as_str()),
        _ => None,
    };
    let bare = match &chord.key {
        Key::Character(s) => Key::Character(SmolStr::new(s.to_lowercase())),
        k => k.clone(),
    };
    let mac = cfg!(target_os = "macos");
    let flags = modes.kitty_flags;
    let kitty = if flags & !1 != 0 {
        use crate::kittyreport::{encode, Ev, Kind};
        let ev = |kind| Ev {
            logical: &chord.key,
            bare: &bare,
            text: typed,
            code: None,
            numpad: false,
            kind,
        };
        encode(flags, &ev(Kind::Press), m, mac, false).map(|mut b| {
            b.extend(encode(flags, &ev(Kind::Release), m, mac, false).unwrap_or_default());
            b
        })
    } else {
        crate::keykitty::encode(&chord.key, &bare, typed, m, flags != 0, mac, false)
    };
    kitty
        .or_else(|| crate::otherkeys::chord(&chord.key, &bare, typed, m, modes))
        .unwrap_or_else(|| legacy(chord, modes))
}

/// The legacy encoding: what [`crate::session::key_to_bytes`] sends.
fn legacy(chord: &Chord, modes: InputModes) -> Vec<u8> {
    let m = chord.mods;
    match &chord.key {
        Key::Named(n) => crate::keyenc::named(*n, m, modes.app_cursor, modes.alt_screen)
            .or_else(|| crate::session::named_bytes_shift(*n, m.shift))
            .unwrap_or_default(),
        key => {
            let typed = crate::session::typed_bytes(key, None, m.ctrl).unwrap_or_default();
            // Alt as Meta: ESC before the key, as an Option-as-Meta press sends.
            match m.alt {
                true => [vec![0x1b], typed].concat(),
                false => typed,
            }
        }
    }
}

#[cfg(test)]
#[path = "panekeys_tests.rs"]
mod tests;
