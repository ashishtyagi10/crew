//! One key press, the bytes each pane's program gets.
use crate::app::CrewApp;
use crate::keyenc::Mods;
use crate::pane::PaneContent;
use crate::pointer::prog::app_tests::{app_with, feed, term_pane};
use std::io::Write;
use std::sync::{Arc, Mutex};
use winit::keyboard::Key;

type Sent = Arc<Mutex<Vec<u8>>>;

struct Tape(Sent);

impl Write for Tape {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Two panes, the second focused, each one's input on tape.
fn two() -> (CrewApp, [Sent; 2]) {
    let mut app = app_with(vec![term_pane(None), term_pane(None)], false, 1);
    let tapes = [Sent::default(), Sent::default()];
    for (pane, tape) in app.panes.iter_mut().zip(&tapes) {
        if let PaneContent::Terminal(t) = &mut pane.content {
            t.input = Box::new(Tape(tape.clone()));
        }
    }
    (app, tapes)
}

/// Ctrl+A as `keyroute` sends it: the control byte, or a pane's own form.
fn ctrl_a(app: &mut CrewApp) {
    let k = Key::Character("a".into());
    let m = Mods {
        ctrl: true,
        ..Mods::default()
    };
    app.write_key(&k, &[1], |modes| {
        crate::otherkeys::chord(&k, &k, Some("a"), m, modes)
    });
}

fn took(t: &Sent) -> String {
    let b = std::mem::take(&mut *t.lock().unwrap());
    String::from_utf8(b).unwrap().replace('\x1b', "^")
}

/// vim was told its level is on and then maps Ctrl+A only from the encoded
/// form (measured with vim 9.1), so synchronized typing gives it that, and the
/// shell beside it the byte it reads.
#[test]
fn a_broadcast_key_goes_to_each_pane_in_the_form_it_asked_for() {
    let _g = crate::app::theme_test_guard();
    let (mut app, [vim, sh]) = two();
    feed(&mut app, 0, b"\x1b[>4;2m");
    app.broadcast = true;
    ctrl_a(&mut app);
    assert_eq!(
        (took(&vim), took(&sh)),
        ("^[27;5;97~".into(), "\x01".into())
    );
    // A kitty program under `/broadcast` keeps the legacy byte.
    feed(&mut app, 0, b"\x1b[>1u");
    ctrl_a(&mut app);
    assert_eq!((took(&vim), took(&sh)), ("\x01".into(), "\x01".into()));
}

#[test]
fn a_key_goes_to_the_focused_pane_alone_by_its_own_level() {
    let _g = crate::app::theme_test_guard();
    let (mut app, [other, focused]) = two();
    feed(&mut app, 0, b"\x1b[>4;2m");
    ctrl_a(&mut app);
    assert_eq!((took(&other), took(&focused)), ("".into(), "\x01".into()));
    feed(&mut app, 1, b"\x1b[>4;2m");
    ctrl_a(&mut app);
    assert_eq!(
        (took(&other), took(&focused)),
        ("".into(), "^[27;5;97~".into())
    );
}
