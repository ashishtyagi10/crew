//! The pane server's snapshot reads state alacritty keeps private. crew
//! vendors alacritty_terminal 0.26.0 with read-only getters for it (see the
//! note in the workspace Cargo.toml). This test calls every getter, so an
//! upgrade that drops the block, or a manifest that stops resolving the crate
//! to `vendor/`, fails to compile here instead of breaking a reattach.
use alacritty_terminal::event::VoidListener;
use alacritty_terminal::index::Line;
use alacritty_terminal::term::test::TermSize;
use alacritty_terminal::term::{Config, Term};
use alacritty_terminal::vte::ansi::{CharsetIndex, Processor};

#[test]
fn vendored_alacritty_getters_are_applied() {
    let mut term = Term::new(
        Config {
            kitty_keyboard: true,
            ..Config::default()
        },
        &TermSize::new(20, 6),
        VoidListener,
    );
    let mut parser: Processor = Processor::new();
    // Primary text, then alt screen; a region; a tab stop at col 3; G1 in use;
    // a pushed title; a kitty mode pushed on the alt screen.
    parser.advance(
        &mut term,
        b"keep\x1b[?1049h\x1b[2;5r\x1b[3G\x1bH\x0e\x1b]2;t\x07\x1b[22;0t\x1b[>1u",
    );
    assert_eq!(
        term.inactive_grid()[Line(0)][alacritty_terminal::index::Column(0)].c,
        'k'
    );
    term.inactive_grid_mut().update_history(7);
    assert_eq!(*term.scroll_region(), Line(1)..Line(5));
    assert!(term.tab_stops()[2], "HTS at column 3 is not reported");
    assert_eq!(term.active_charset(), CharsetIndex::G1);
    assert_eq!(term.title_stack(), &[Some("t".to_string())]);
    let (active, inactive) = term.keyboard_mode_stacks();
    assert_eq!((active.len(), inactive.len()), (1, 0));
}
