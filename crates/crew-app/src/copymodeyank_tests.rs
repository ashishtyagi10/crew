//! `y`, Esc and q, and what leaving does: the end of a copy-mode session.
use super::tests::{app_with, key, keys, press, said, term, yank, TEXT};
use winit::keyboard::{Key, ModifiersState, NamedKey};

#[test]
fn y_copies_the_selected_text_says_how_much_and_leaves() {
    let (mut app, sent) = app_with(TEXT);
    app.copy_mode_toggle();
    keys(&mut app, "kk0vee");
    assert_eq!(
        term(&app).copy.as_ref().unwrap().sel.map(|s| s.0),
        Some(crew_term::CopySel::Char)
    );
    assert_eq!(yank(&mut app).as_deref(), Some("alpha beta"));
    assert!(term(&app).copy.is_none(), "yank leaves copy mode");
    assert_eq!(term(&app).pty.display_offset(), 0);
    assert_eq!(term(&app).pty.sel_text(), None, "the highlight is gone");
    assert!(sent.lock().unwrap().is_empty());
}

#[test]
fn a_line_yank_reports_its_lines() {
    let (mut app, _) = app_with(TEXT);
    app.copy_mode_toggle();
    keys(&mut app, "kkVj");
    assert_eq!(yank(&mut app).as_deref(), Some("alpha beta\ngamma delta\n"));
    assert!(said(&app).contains("copied 2 lines"), "{:?}", said(&app));
}

#[test]
fn y_with_nothing_selected_copies_nothing_and_stays() {
    let (mut app, _) = app_with(TEXT);
    app.copy_mode_toggle();
    assert_eq!(yank(&mut app), None);
    assert!(term(&app).copy.is_some(), "the caret is not thrown away");
    assert!(said(&app).contains("nothing selected"), "{:?}", said(&app));
}

#[test]
fn a_failed_clipboard_keeps_the_selection() {
    let (mut app, _) = app_with(TEXT);
    app.copy_mode_toggle();
    keys(&mut app, "kk0ve");
    app.copy_mode_yank_to(&mut |_| false);
    assert!(term(&app).copy.is_some());
    assert!(said(&app).contains("clipboard unavailable"));
}

#[test]
fn escape_and_q_leave_without_copying() {
    for exit in ["esc", "q"] {
        let (mut app, _) = app_with(TEXT);
        app.copy_mode_toggle();
        keys(&mut app, "kkv");
        let k = match exit {
            "q" => Key::Character("q".into()),
            _ => Key::Named(NamedKey::Escape),
        };
        assert!(key(&mut app, &k, ModifiersState::empty()));
        assert!(term(&app).copy.is_none(), "{exit}");
        assert_eq!(term(&app).pty.sel_text(), None, "{exit}");
        assert!(!said(&app).contains("copied"), "{exit}: {:?}", said(&app));
    }
}

#[test]
fn the_chord_toggles_and_opening_the_find_bar_ends_copy_mode() {
    let (mut app, _) = app_with(TEXT);
    app.copy_mode_toggle();
    assert!(term(&app).copy.is_some());
    assert!(app.term_find_open());
    assert!(term(&app).copy.is_none(), "one modal at a time");
    app.copy_mode_toggle();
    assert!(term(&app).find.is_none(), "copy mode closes the find bar");
    app.copy_mode_toggle();
    assert!(term(&app).copy.is_none(), "the chord again leaves");
}

#[test]
fn copy_mode_ends_when_the_pane_loses_the_keys() {
    let (mut app, _) = app_with(TEXT);
    app.copy_mode_toggle();
    app.input.focused = true;
    assert!(!press(&mut app, "j"), "the input bar has the key");
    assert!(term(&app).copy.is_none());
}

/// A block pulled up and to the right took a column too few at each side.
#[test]
fn a_block_yanked_up_and_to_the_right_keeps_its_edge_columns() {
    let (mut app, _) = app_with("abcde\r\nABCDE");
    app.copy_mode_toggle();
    keys(&mut app, "0l");
    key(
        &mut app,
        &Key::Character("v".into()),
        ModifiersState::CONTROL,
    );
    keys(&mut app, "kll");
    assert_eq!(yank(&mut app).as_deref(), Some("bcd\nBCD"));
}
