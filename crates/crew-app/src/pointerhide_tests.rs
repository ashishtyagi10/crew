//! Which keys hide the pointer, and what brings it back.
use super::types;
use crate::app::CrewApp;
use winit::keyboard::{Key, ModifiersState, NamedKey, SmolStr};

fn ch(c: &str) -> Key {
    Key::Character(SmolStr::new(c))
}

/// The chord modifier: Cmd on macOS, Ctrl elsewhere.
fn chord() -> ModifiersState {
    if cfg!(target_os = "macos") {
        ModifiersState::SUPER
    } else {
        ModifiersState::CONTROL
    }
}

#[test]
fn a_typed_letter_enter_or_arrow_hides_it() {
    let none = ModifiersState::empty();
    assert!(types(&ch("a"), none, false));
    assert!(types(&ch("A"), ModifiersState::SHIFT, false));
    assert!(types(&Key::Named(NamedKey::Enter), none, false));
    assert!(types(&Key::Named(NamedKey::ArrowUp), none, false));
}

#[test]
fn a_bare_modifier_a_chord_or_a_synthetic_key_does_not() {
    let none = ModifiersState::empty();
    for m in [
        NamedKey::Shift,
        NamedKey::Control,
        NamedKey::Alt,
        NamedKey::Super,
        NamedKey::CapsLock,
    ] {
        assert!(!types(&Key::Named(m), none, false), "{m:?}");
    }
    assert!(!types(&ch("k"), chord(), false), "a chord is a command");
    assert!(!types(&ch("a"), none, true), "a key replayed on focus");
}

#[test]
fn a_real_move_shows_it_and_a_still_one_does_not() {
    let mut app = CrewApp {
        cursor: (40.0, 20.0),
        ..Default::default()
    };
    app.set_pointer_hidden(true);
    app.pointer_moved_to((40.0, 20.0));
    assert!(app.pointer_hidden, "a relayout at the same spot");
    app.pointer_moved_to((41.0, 20.0));
    assert!(!app.pointer_hidden);
}

#[test]
fn focus_loss_shows_it() {
    let mut app = CrewApp::default();
    app.set_pointer_hidden(true);
    app.pointer_hide_on(&winit::event::WindowEvent::Focused(false));
    assert!(!app.pointer_hidden);
    app.set_pointer_hidden(true);
    app.pointer_hide_on(&winit::event::WindowEvent::Focused(true));
    assert!(app.pointer_hidden, "gaining focus leaves it as it was");
}

#[test]
fn a_typed_key_hides_it_only_while_it_is_over_crew() {
    let mut app = CrewApp::default();
    app.pointer_typed(&ch("a"), false);
    assert!(!app.pointer_hidden, "the pointer is over another window");
    app.cursor_in = true; // as the first CursorMoved sets it
    app.pointer_typed(&Key::Named(NamedKey::Shift), false);
    assert!(!app.pointer_hidden, "a bare modifier");
    app.pointer_typed(&ch("a"), false);
    assert!(app.pointer_hidden);
}
