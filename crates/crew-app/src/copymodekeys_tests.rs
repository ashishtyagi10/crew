use crate::app::CrewApp;
use crate::pane::{Pane, PaneContent, TermPane};
use crew_term::{GridSize, PtyTerm, TermModel};
use std::io::Write;
use std::sync::{Arc, Mutex};
use winit::keyboard::{Key, ModifiersState, NamedKey, SmolStr};

/// A writer that remembers what the program in the pane was sent.
pub(super) struct Tap(Arc<Mutex<Vec<u8>>>);

impl Write for Tap {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

pub(super) const TEXT: &str = "alpha beta\r\ngamma delta\r\nzeta";

/// An app with one terminal pane (a `/bin/cat` pty holding `text`), and the
/// tap on what its program is sent.
pub(super) fn app_with(text: &str) -> (CrewApp, Arc<Mutex<Vec<u8>>>) {
    let grid = GridSize { cols: 30, rows: 6 };
    let mut pty = PtyTerm::spawn_in(grid, "/bin/cat", &[], Some(&std::env::temp_dir())).unwrap();
    pty.feed(text.as_bytes());
    let sent = Arc::new(Mutex::new(Vec::new()));
    let mut app = CrewApp::default();
    app.panes.push(Pane {
        glide: crate::glide::Glide::default(),
        content: PaneContent::Terminal(Box::new(TermPane {
            pty,
            input: Box::new(Tap(sent.clone())),
            cmd: None,
            cmd_since: None,
            tail: Default::default(),
            read_at: 0,
            spans: Default::default(),
            trail: Default::default(),
            find: None,
            copy: None,
            claude_file: None,
            images: Default::default(),
        })),
        grid,
        rect: crate::spawn::PLACEHOLDER_RECT,
        label: None,
        name: None,
        dir: None,
        activity: false,
        bell: false,
        hidden: false,
        attention: None,
        born_ms: crate::anim::now_ms(),
        uid: crate::paneaddr::next_uid(),
        zoom: None,
        tab: 0,
    });
    app.focused = 0;
    (app, sent)
}

pub(super) fn term(app: &CrewApp) -> &TermPane {
    match &app.panes[0].content {
        PaneContent::Terminal(t) => t,
        _ => unreachable!(),
    }
}

pub(super) fn press(app: &mut CrewApp, k: &str) -> bool {
    key(
        app,
        &Key::Character(SmolStr::new(k)),
        ModifiersState::empty(),
    )
}

pub(super) fn key(app: &mut CrewApp, k: &Key, mods: ModifiersState) -> bool {
    app.copy_mode_event(k, true, mods)
}

pub(super) fn keys(app: &mut CrewApp, ks: &str) {
    ks.chars().for_each(|c| {
        assert!(press(app, &c.to_string()), "{c} was not copy mode's");
    });
}

/// What the status line says.
pub(super) fn said(app: &CrewApp) -> String {
    app.status.as_ref().map(|s| s.0.clone()).unwrap_or_default()
}

/// Yank into a vector instead of the clipboard.
pub(super) fn yank(app: &mut CrewApp) -> Option<String> {
    let mut got = None;
    app.copy_mode_yank_to(&mut |t| {
        got = Some(t);
        true
    });
    got
}

#[test]
fn every_key_is_swallowed_and_none_reaches_the_program() {
    let (mut app, sent) = app_with(TEXT);
    // Positive control: outside copy mode, the key is the pane's and arrives.
    assert!(!press(&mut app, "x"), "closed: not copy mode's");
    assert_eq!(app.write_to_terminals(b"x"), 1);
    assert_eq!(sent.lock().unwrap().as_slice(), b"x");
    sent.lock().unwrap().clear();

    app.copy_mode_toggle();
    assert!(term(&app).copy.is_some());
    for k in ["x", "d", "i", "a", "1", " ", "\r", "ab"] {
        assert!(press(&mut app, k), "{k:?}");
    }
    for k in [
        NamedKey::Enter,
        NamedKey::Space,
        NamedKey::Tab,
        NamedKey::Backspace,
    ] {
        assert!(
            key(&mut app, &Key::Named(k), ModifiersState::empty()),
            "{k:?}"
        );
    }
    assert!(key(
        &mut app,
        &Key::Character("c".into()),
        ModifiersState::CONTROL
    ));
    assert!(app.copy_mode_event(&Key::Character("x".into()), false, ModifiersState::empty()));
    // A paste or a composed character (both go through this) is held back too.
    assert_eq!(app.write_to_terminals(b"pasted"), 0);
    assert!(sent.lock().unwrap().is_empty(), "nothing reached the PTY");
}

#[test]
fn a_crew_chord_still_passes_through() {
    let (mut app, _) = app_with(TEXT);
    app.copy_mode_toggle();
    let crew = match cfg!(target_os = "macos") {
        true => ModifiersState::SUPER,
        false => ModifiersState::ALT,
    };
    assert!(
        !key(&mut app, &Key::Character("c".into()), crew),
        "Cmd+C is crew's"
    );
    assert!(term(&app).copy.is_some());
}
