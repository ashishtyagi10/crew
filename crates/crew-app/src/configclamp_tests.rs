use crate::config::CrewConfig;
use crew_term::{GridSize, HeadlessTerm, TermModel};

/// `load()` runs `clamped()`, which rebuilds the struct field by field: a
/// field it leaves out resets on every load (`last_seen_version` did).
#[test]
fn load_keeps_bold_is_bright() {
    assert!(CrewConfig::from_toml_str("bold_is_bright = true\n").bold_is_bright);
    assert!(
        !CrewConfig::from_toml_str("").bold_is_bright,
        "off by default"
    );
}

/// The setting reaches the pane: `ESC[1;31m` draws the theme's bright red
/// (slot 9) with it on and its red (slot 1) with it off; plain red is red.
#[test]
fn publishing_bold_is_bright_draws_bold_red_bright() {
    let _g = crate::app::theme_test_guard();
    let fg = |bytes: &[u8]| {
        let mut t = HeadlessTerm::new(GridSize { cols: 10, rows: 2 });
        t.feed(bytes);
        t.cells(false)
            .iter()
            .find(|c| c.c == 'X')
            .expect("X drawn")
            .fg
    };
    let ansi = crew_theme::theme().ansi;
    let (red, bright) = (ansi[1], ansi[9]);
    assert_ne!(red, bright, "the pinned palette tells the slots apart");
    CrewConfig::from_toml_str("bold_is_bright = true\n").publish_appearance_sources();
    let on = fg(b"\x1b[1;31mX");
    let plain = fg(b"\x1b[31mX");
    CrewConfig::default().publish_appearance_sources();
    let off = fg(b"\x1b[1;31mX");
    assert_eq!(on, fg(b"\x1b[91mX"), "bold red on = what bright red draws");
    assert_eq!(plain, fg(b"\x1b[31mX"), "plain red is red either way");
    assert_ne!(on, off, "the knob changes what is drawn");
    assert_eq!(off, plain, "off: bold red is red");
}
