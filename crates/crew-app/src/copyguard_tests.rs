//! Copy mode's guards: what it ends on, and what it keeps from the program.
use super::tests::{app_with, keys, said, term, TEXT};
use crate::copyguard::{why_ended, Base};
use crew_term::TermModel;

fn long() -> String {
    (0..20).map(|i| format!("row {i:02}\r\n")).collect()
}

const BASE: Base = Base {
    alt: false,
    cols: 30,
    rows: 6,
    hist: 100,
};

#[test]
fn the_screen_changing_under_the_caret_ends_the_mode() {
    assert_eq!(why_ended(BASE, BASE, false), None, "nothing changed");
    let more = Base { hist: 140, ..BASE };
    assert_eq!(why_ended(BASE, more, false), None, "output is no change");
    let taller = Base {
        rows: 9,
        hist: 97,
        ..BASE
    };
    assert_eq!(why_ended(BASE, taller, false), None, "a taller window");
    let cases = [
        (Base { alt: true, ..BASE }, false, "alt screen"),
        (Base { cols: 20, ..BASE }, false, "resize reflow"),
        (Base { hist: 0, ..BASE }, false, "scrollback cleared"),
        (BASE, true, "the program exited"),
    ];
    for (now, exited, what) in cases {
        let got = why_ended(BASE, now, exited);
        assert!(got.is_some_and(|s| s.contains("screen changed")), "{what}");
    }
}

#[test]
fn the_per_frame_check_ends_copy_mode_when_the_program_switches_screens() {
    let (mut app, _) = app_with(TEXT);
    app.copy_mode_toggle();
    app.copy_mode_check();
    assert!(term(&app).copy.is_some(), "a quiet screen keeps it");
    if let crate::pane::PaneContent::Terminal(t) = &mut app.panes[0].content {
        t.pty.feed(b"\x1b[?1049h");
    }
    app.copy_mode_check();
    assert!(term(&app).copy.is_none());
    assert!(said(&app).contains("copy mode ended"), "{}", said(&app));
}

#[test]
fn clearing_the_scrollback_ends_copy_mode_and_a_full_one_does_not() {
    let (mut app, _) = app_with(&long());
    if let crate::pane::PaneContent::Terminal(t) = &mut app.panes[0].content {
        t.pty.set_scrollback(10);
    }
    app.copy_mode_toggle();
    keys(&mut app, "g");
    let feed = |app: &mut crate::app::CrewApp, b: &[u8]| {
        if let crate::pane::PaneContent::Terminal(t) = &mut app.panes[0].content {
            t.pty.feed(b);
        }
    };
    // Output at a full scrollback drops its top lines, which is no break.
    feed(&mut app, long().as_bytes());
    app.copy_mode_check();
    assert!(term(&app).copy.is_some(), "{}", said(&app));
    let m = term(&app).copy.as_ref().unwrap();
    assert!(m.row(&term(&app).pty, 6).is_some(), "the caret is drawn");
    feed(&mut app, b"\x1b[3J");
    app.copy_mode_check();
    assert!(term(&app).copy.is_none(), "ESC[3J ended it");
    assert!(said(&app).contains("screen changed"), "{}", said(&app));
}

#[test]
fn the_per_frame_check_holds_a_caret_whose_line_left_a_full_scrollback() {
    let (mut app, _) = app_with(&long());
    if let crate::pane::PaneContent::Terminal(t) = &mut app.panes[0].content {
        t.pty.set_scrollback(10);
    }
    app.copy_mode_toggle();
    keys(&mut app, "g");
    let top = term(&app).copy.as_ref().unwrap().caret.line;
    if let crate::pane::PaneContent::Terminal(t) = &mut app.panes[0].content {
        t.pty.feed(long().as_bytes());
    }
    app.copy_mode_check();
    let m = term(&app).copy.as_ref().expect("still on");
    let first = term(&app).pty.screen_line() as i64 + i64::from(term(&app).pty.copy_span().0);
    assert!(top < first && m.caret.line == first, "{top} {first}");
}

#[test]
fn paste_and_file_drop_write_nothing_while_copy_mode_is_on() {
    let (mut app, sent) = app_with(&long());
    // Positive controls: outside copy mode both arrive.
    app.paste_text("hi".into());
    app.drop_file(std::path::Path::new("/tmp/a"));
    let arrived = sent.lock().unwrap().clone();
    assert!(arrived.starts_with(b"hi"), "{arrived:?}");
    assert!(arrived.ends_with(b"'/tmp/a' "), "{arrived:?}");
    sent.lock().unwrap().clear();

    app.copy_mode_toggle();
    keys(&mut app, "g");
    let off = term(&app).pty.display_offset();
    assert!(off > 0, "reading the scrollback");
    app.paste_text("hi".into());
    app.paste_or_find();
    assert!(said(&app).contains("then paste"), "{}", said(&app));
    app.drop_file(std::path::Path::new("/tmp/a"));
    assert!(sent.lock().unwrap().is_empty(), "nothing reached the PTY");
    assert_eq!(term(&app).pty.display_offset(), off, "the view stayed");
    assert!(term(&app).copy.is_some());
}

#[test]
fn the_wheel_and_shift_page_keys_stay_here_while_copy_mode_is_on() {
    let (mut app, sent) = app_with(&long());
    if let crate::pane::PaneContent::Terminal(t) = &mut app.panes[0].content {
        // A full-screen program that wants the mouse.
        t.pty.feed(b"\x1b[?1049h\x1b[?1000h\x1b[?1006h");
    }
    let cell = ((0, 0), None);
    assert!(crate::wheelfwd::forward_wheel(
        &mut app.panes[0],
        1,
        cell,
        0
    ));
    app.scroll_focused_page(true);
    app.scroll_focused_end(true);
    assert!(
        !sent.lock().unwrap().is_empty(),
        "control: it was forwarded"
    );
    sent.lock().unwrap().clear();

    app.copy_mode_toggle();
    assert!(!crate::wheelfwd::forward_wheel(
        &mut app.panes[0],
        1,
        cell,
        0
    ));
    app.scroll_focused_page(true);
    app.scroll_focused_end(true);
    crate::scroll::forward_to_program(&mut app.panes[0], b"x");
    assert!(sent.lock().unwrap().is_empty(), "nothing reached the PTY");
}

#[test]
fn a_press_in_the_pane_leaves_copy_mode_without_yanking() {
    let (mut app, sent) = app_with(&long());
    app.copy_mode_toggle();
    keys(&mut app, "gv");
    assert!(term(&app).pty.sel_text().is_some());
    app.copy_mode_press_on(0);
    assert!(term(&app).copy.is_none());
    assert_eq!(term(&app).pty.sel_text(), None, "the selection went");
    assert!(!said(&app).contains("copied"), "{}", said(&app));
    assert!(said(&app).contains("copy mode ended"));
    assert!(sent.lock().unwrap().is_empty());
    app.copy_mode_press_on(0); // not in copy mode: nothing happens
}
