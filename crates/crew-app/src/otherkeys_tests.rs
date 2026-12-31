use super::*;
use winit::keyboard::SmolStr;

fn mods(s: &str) -> Mods {
    Mods {
        shift: s.contains('S'),
        alt: s.contains('A'),
        ctrl: s.contains('C'),
    }
}

/// `own` / `bare` under modifiers `m` on a Mac whose Option is Meta.
fn text(own: &str, bare: &str, m: &str, level: u8) -> Option<String> {
    on(own, bare, None, m, level, true, true)
}

fn on(
    own: &str,
    bare: &str,
    typed: Option<&str>,
    m: &str,
    level: u8,
    mac: bool,
    meta: bool,
) -> Option<String> {
    let key = |s: &str| Key::Character(SmolStr::new(s));
    encode(&key(own), &key(bare), typed, mods(m), level, mac, meta)
        .map(|b| String::from_utf8(b).unwrap().replace('\x1b', "^"))
}

fn key(n: NamedKey, m: &str, level: u8) -> Option<String> {
    let k = Key::Named(n);
    encode(&k, &k, None, mods(m), level, true, true)
        .map(|b| String::from_utf8(b).unwrap().replace('\x1b', "^"))
}

fn is(got: Option<String>, want: &str) {
    assert_eq!(got.as_deref(), Some(want));
}

/// xterm's own table for a US keyboard, level 2.
#[test]
fn level_two_encodes_every_ctrl_and_alt_text_key() {
    is(text("a", "a", "C", 2), "^[27;5;97~");
    is(text("a", "a", "A", 2), "^[27;3;97~");
    is(text("a", "a", "CA", 2), "^[27;7;97~");
    is(text("i", "i", "C", 2), "^[27;5;105~");
    is(text(";", ";", "C", 2), "^[27;5;59~");
    is(text("[", "[", "C", 2), "^[27;5;91~");
    is(text("1", "1", "C", 2), "^[27;5;49~");
}

/// The code is the shifted character's, unlike the kitty form.
#[test]
fn shift_picks_the_shifted_character() {
    is(text("A", "a", "CS", 2), "^[27;6;65~");
    is(text("a", "a", "CS", 2), "^[27;6;65~");
    is(text("!", "1", "CS", 2), "^[27;6;33~");
    // Option composed it on a Mac: the letter is still known, a symbol is not.
    is(text("Å", "a", "SA", 2), "^[27;4;65~");
    assert_eq!(text("˘", ".", "SA", 2), None);
    is(on(">", ".", None, "SA", 2, false, false), "^[27;4;62~");
}

/// Off a Mac Ctrl+Alt is AltGr only when it composed something: a capital is
/// Shift's.
#[test]
fn a_capital_is_not_altgr() {
    is(
        on("A", "a", Some("A"), "CAS", 2, false, false),
        "^[27;8;65~",
    );
}

#[test]
fn typed_text_stays_text() {
    for level in [1, 2] {
        assert_eq!(text("a", "a", "", level), None);
        assert_eq!(text("A", "a", "S", level), None);
        assert_eq!(key(NamedKey::Space, "S", level), None);
        assert_eq!(key(NamedKey::Space, "", level), None);
        // A Mac's Option types unless it is Meta; AltGr types off a Mac.
        assert_eq!(on("å", "a", None, "A", level, true, false), None);
        assert_eq!(on("@", "q", Some("@"), "CA", level, false, false), None);
    }
    // Option+Space is a no-break space there, with Meta off.
    let sp = Key::Named(NamedKey::Space);
    assert_eq!(encode(&sp, &sp, None, mods("A"), 2, true, false), None);
}

#[test]
fn level_two_named_keys() {
    use NamedKey::*;
    is(key(Enter, "S", 2), "^[27;2;13~");
    is(key(Enter, "C", 2), "^[27;5;13~");
    is(key(Enter, "A", 2), "^[27;3;13~");
    is(key(Tab, "CS", 2), "^[27;6;9~");
    is(key(Tab, "A", 2), "^[27;3;9~");
    is(key(Escape, "S", 2), "^[27;2;27~");
    is(key(Space, "C", 2), "^[27;5;32~");
    is(key(Space, "A", 2), "^[27;3;32~");
}

/// Shift+Tab is `CSI Z` and Backspace its byte everywhere; the keys alone and
/// the arrows are `keyenc`'s.
#[test]
fn keys_that_keep_their_legacy_bytes() {
    use NamedKey::*;
    for level in [1, 2] {
        assert_eq!(key(Tab, "S", level), None);
        for m in ["S", "C", "A", "CS"] {
            assert_eq!(key(Backspace, m, level), None, "{m}");
            assert_eq!(key(ArrowLeft, m, level), None, "{m}");
            assert_eq!(key(F5, m, level), None, "{m}");
        }
        for n in [Enter, Tab, Escape] {
            assert_eq!(key(n, "", level), None);
        }
    }
}

#[test]
fn level_one_sends_only_what_has_no_old_form() {
    use NamedKey::*;
    is(key(Enter, "S", 1), "^[27;2;13~");
    is(key(Enter, "C", 1), "^[27;5;13~");
    is(key(Tab, "C", 1), "^[27;5;9~");
    is(text(";", ";", "C", 1), "^[27;5;59~");
    is(text("1", "1", "C", 1), "^[27;5;49~");
    is(text("!", "1", "CS", 1), "^[27;6;33~");
    for (own, m) in [
        ("a", "C"),
        ("a", "CS"),
        ("a", "CA"),
        ("a", "A"),
        ("[", "C"),
        ("/", "C"),
        (";", "A"),
    ] {
        assert_eq!(text(own, own, m, 1), None, "{own} {m}");
    }
    for (n, m) in [
        (Enter, "A"),
        (Tab, "A"),
        (Escape, "A"),
        (Escape, "C"),
        (Space, "C"),
        (Space, "A"),
    ] {
        assert_eq!(key(n, m, 1), None, "{n:?} {m}");
    }
}

#[test]
fn kitty_flags_broadcast_and_level_zero_leave_it_off() {
    let modes = |other_keys, kitty_flags| InputModes {
        other_keys,
        kitty_flags,
        kitty_keys: kitty_flags != 0,
        ..InputModes::default()
    };
    assert_eq!(level(modes(2, 0), false), 2);
    assert_eq!(level(modes(1, 0), false), 1);
    assert_eq!(level(modes(2, 0), true), 0, "broadcast");
    assert_eq!(level(modes(2, 1), false), 0, "kitty wins");
    assert_eq!(text("a", "a", "C", 0), None);
    assert_eq!(key(NamedKey::Enter, "C", 0), None);
}
