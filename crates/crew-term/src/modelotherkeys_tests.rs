//! xterm's modifyOtherKeys level as a program drives it (a patch in the
//! vendored alacritty_terminal, see the workspace Cargo.toml), and where a
//! killed program's goes.
use super::leftover_reset;
use crate::model::{GridSize, TermCore};

fn core() -> TermCore {
    TermCore::new(GridSize { cols: 30, rows: 4 })
}

fn level(c: &TermCore) -> u8 {
    c.input_modes().other_keys
}

/// The bytes `/usr/bin/vim` 9.1 wrote in a crew pane: at start, its query,
/// and on `:q`.
#[test]
fn vims_own_bytes_turn_it_on_and_off() {
    let mut c = core();
    assert_eq!(level(&c), 0);
    c.feed(b"\x1b[?1049h\x1b[>4;2m\x1b[?1h\x1b=");
    assert_eq!(level(&c), 2);
    c.feed(b"\x1b[?4m");
    assert_eq!(c.take_replies().as_deref(), Some("\x1b[>4;2m"));
    c.feed(b"\x1b[?1049l\x1b[?25h\x1b[>4;m");
    assert_eq!(level(&c), 0);
    c.feed(b"\x1b[?4m");
    assert_eq!(c.take_replies().as_deref(), Some("\x1b[>4;0m"));
}

/// Level 1 (emacs), the short off form, a full reset, and an SGR that only
/// looks like it.
#[test]
fn every_way_off() {
    let mut c = core();
    for off in ["\x1b[>4m", "\x1b[>4;0m", "\x1bc"] {
        c.feed(b"\x1b[>4;1m");
        assert_eq!(level(&c), 1);
        c.feed(b"\x1b[4;2m\x1b[>1;2m\x1b[0m");
        assert_eq!(level(&c), 1);
        c.feed(off.as_bytes());
        assert_eq!(level(&c), 0, "{off:?}");
    }
}

/// `kill -9` on vim: the shell's prompt mark takes the level with the
/// alternate screen, once per command. A shell that asks for it itself after
/// its prompt (fish) keeps it when the prompt is redrawn.
#[test]
fn a_killed_vims_level_goes_at_the_prompt() {
    let mut c = core();
    c.feed(b"\x1b]133;A\x07$ \x1b]133;C\x07\x1b[?1049h\x1b[>4;2m");
    assert_eq!(level(&c), 2);
    c.feed(b"\x1b]133;D\x07\x1b]133;A\x07$ ");
    assert_eq!(level(&c), 0);
    c.feed(b"\x1b[>4;1m\x1b]133;A\x07$ ");
    assert_eq!(level(&c), 1, "the shell's own");
}

/// A shell with no marks: the foreground poll's reset takes it, never on the
/// alternate screen.
#[test]
fn a_shell_without_marks_gets_it_cleared_by_the_poll() {
    let mut c = core();
    c.feed(b"\x1b[>4;2m");
    let reset = leftover_reset(c.input_modes(), false, false, false).expect("a leftover");
    assert_eq!(leftover_reset(c.input_modes(), false, false, true), None);
    c.feed(reset);
    assert_eq!(level(&c), 0);
    c.feed(b"\x1b[?1049h\x1b[>4;2m");
    assert_eq!(leftover_reset(c.input_modes(), false, false, false), None);
}
