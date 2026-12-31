//! A dead program's DECSET 1016 (SGR-Pixels mouse) is cleared when the shell
//! gets the pane back, or the shell's own clicks would arrive in pixels.
use super::*;
use crate::model::TermCore;
use crate::GridSize;

#[test]
fn pixel_mouse_alone_is_a_leftover_and_the_reset_names_it() {
    let m = InputModes {
        pixel_mouse: true,
        ..InputModes::default()
    };
    assert_eq!(leftover_reset(m, false, false, false), Some(RESET));
    let kitty = InputModes {
        kitty_keys: true,
        ..m
    };
    assert_eq!(
        leftover_reset(kitty, false, false, false),
        Some(RESET_KITTY)
    );
    for r in [RESET, RESET_KITTY] {
        assert!(String::from_utf8_lossy(r).contains(";1016;"));
    }
}

#[test]
fn feeding_the_reset_clears_the_mode() {
    let mut core = TermCore::new(GridSize { cols: 40, rows: 6 });
    core.feed(b"\x1b[?1000h\x1b[?1016h");
    let m = core.input_modes();
    assert!(m.pixel_mouse);
    let reset = leftover_reset(m, false, false, true).expect("a leftover");
    core.feed(reset);
    let after = core.input_modes();
    assert!(!after.pixel_mouse && !after.mouse);
}

/// opencode killed with mode 2027 on: zsh counts `👍🏽` as four columns, so
/// with the mode left on, Backspace over one ate the prompt.
#[cfg(unix)]
#[test]
fn a_dead_programs_emoji_widths_go_when_the_shell_is_back() {
    let mut term = PtyTerm::spawn(GridSize { cols: 60, rows: 8 }, "sh").unwrap();
    term.core.feed(b"\x1b[?1049h\x1b[?2027h");
    assert!(!term.release_leftover_modes(), "its program may still run");
    term.core.feed(b"\x1b[?1049l");
    assert!(term.release_leftover_modes());
    assert!(!term.core.clusters());
    assert!(!term.release_leftover_modes(), "nothing left");
}
