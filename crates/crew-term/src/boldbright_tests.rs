use super::lift;
use alacritty_terminal::term::cell::Flags;
use alacritty_terminal::vte::ansi::{Color, NamedColor, Rgb};

/// SGR 1;31 and `38;5;1` both name slot 1; bold-is-bright draws slot 9.
#[test]
fn bold_slots_zero_to_seven_take_their_bright_twin() {
    let red = Color::Named(NamedColor::Red);
    assert_eq!(
        lift(red, Flags::BOLD, true),
        Color::Named(NamedColor::BrightRed)
    );
    assert_eq!(
        lift(Color::Indexed(1), Flags::BOLD, true),
        Color::Indexed(9)
    );
    assert_eq!(
        lift(Color::Indexed(0), Flags::BOLD, true),
        Color::Indexed(8)
    );
    assert_eq!(
        lift(Color::Indexed(7), Flags::BOLD, true),
        Color::Indexed(15)
    );
    let black = Color::Named(NamedColor::Black);
    assert_eq!(
        lift(black, Flags::BOLD, true),
        Color::Named(NamedColor::BrightBlack)
    );
}

/// Off (the default), not bold, or bold AND dim: the colour is the program's.
#[test]
fn off_plain_or_dim_bold_keeps_the_colour() {
    let red = Color::Named(NamedColor::Red);
    assert_eq!(lift(red, Flags::BOLD, false), red);
    assert_eq!(lift(red, Flags::empty(), true), red);
    assert_eq!(lift(red, Flags::DIM_BOLD, true), red);
    assert_eq!(lift(red, Flags::DIM, true), red);
    assert_eq!(
        lift(red, Flags::BOLD | Flags::ITALIC, true),
        Color::Named(NamedColor::BrightRed)
    );
}

/// Already bright, the 256-colour cube, truecolour and the default
/// foreground are not slots 0–7: nothing to brighten.
#[test]
fn colours_outside_the_first_eight_slots_stay() {
    for c in [
        Color::Named(NamedColor::BrightRed),
        Color::Named(NamedColor::Foreground),
        Color::Indexed(8),
        Color::Indexed(15),
        Color::Indexed(196),
        Color::Spec(Rgb { r: 200, g: 0, b: 0 }),
    ] {
        assert_eq!(lift(c, Flags::BOLD, true), c, "{c:?}");
    }
}
