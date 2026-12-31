use super::*;

fn send(name: &str, modes: InputModes) -> Vec<u8> {
    bytes(&parse(name).unwrap(), modes)
}

#[test]
fn legacy_keys_send_what_a_press_sends() {
    let m = InputModes::default();
    assert_eq!(send("ctrl+c", m), [3]);
    assert_eq!(send("Ctrl+C", m), [3]);
    assert_eq!(send("enter", m), b"\r");
    assert_eq!(send("esc", m), [0x1b]);
    assert_eq!(send("shift+tab", m), b"\x1b[Z");
    assert_eq!(send("alt+b", m), b"\x1bb");
    assert_eq!(send("alt+left", m), b"\x1bb");
    assert_eq!(send("f5", m), b"\x1b[15~");
    assert_eq!(send("A", m), b"A");
    assert_eq!(send("shift+a", m), b"A");
    assert_eq!(send("+", m), b"+");
    let app = InputModes {
        app_cursor: true,
        ..m
    };
    assert_eq!(send("up", app), b"\x1bOA");
}

/// A program that turned the kitty protocol on gets kitty's form, as a real
/// press would send it: Ctrl+C is `CSI 99;5u`, not 0x03.
#[test]
fn kitty_programs_get_kitty_keys() {
    let k = InputModes {
        kitty_keys: true,
        kitty_flags: 1,
        ..Default::default()
    };
    assert_eq!(send("ctrl+c", k), b"\x1b[99;5u");
    // With event types on (flag 2) a press is followed by its release.
    let ev = InputModes {
        kitty_keys: true,
        kitty_flags: 3,
        ..Default::default()
    };
    assert_eq!(send("ctrl+c", ev), b"\x1b[99;5u\x1b[99;5:3u");
}

/// A program that asked for xterm's modifyOtherKeys (vim) gets that form,
/// and the kitty one when it asked for both.
#[test]
fn modify_other_keys_programs_get_xterms_form() {
    let vim = InputModes {
        other_keys: 2,
        ..Default::default()
    };
    assert_eq!(send("ctrl+i", vim), b"\x1b[27;5;105~");
    assert_eq!(send("ctrl+shift+a", vim), b"\x1b[27;6;65~");
    assert_eq!(send("ctrl+alt+shift+a", vim), b"\x1b[27;8;65~");
    assert_eq!(send("alt+x", vim), b"\x1b[27;3;120~");
    assert_eq!(send("tab", vim), b"\t");
    assert_eq!(send("shift+tab", vim), b"\x1b[Z");
    let both = InputModes {
        kitty_keys: true,
        kitty_flags: 1,
        ..vim
    };
    assert_eq!(send("ctrl+i", both), b"\x1b[105;5u");
}

#[test]
fn bad_names_are_refused() {
    assert!(parse("ctrl+").is_err());
    assert!(parse("hyper+a").is_err());
    assert!(parse("f13").is_err());
    assert!(parse("enterr").is_err());
    assert!(
        parse("c+x").is_err(),
        "one-letter modifiers are not aliases"
    );
}
