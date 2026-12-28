//! One door to the clipboard, and what a refusal says.
use super::{put, refuse, text};
use crate::app::CrewApp;

fn said(app: &CrewApp) -> Option<&str> {
    app.status.as_ref().map(|(s, _)| s.as_str())
}

/// The guard that keeps the suite off the user's clipboard: a second file
/// opening its own would copy over it from every test that reaches it.
#[test]
fn only_this_door_opens_the_clipboard() {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            match p.is_dir() {
                true => walk(&p, out),
                false if p.extension().is_some_and(|x| x == "rs") => out.push(p),
                false => {}
            }
        }
    }
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    walk(&src, &mut files);
    // Spelled in two halves, or this file would name it too.
    let name = concat!("arbo", "ard");
    let mut opens: Vec<String> = files
        .iter()
        .filter(|p| std::fs::read_to_string(p).unwrap().contains(name))
        .map(|p| p.strip_prefix(&src).unwrap().display().to_string())
        .collect();
    opens.sort();
    assert_eq!(opens, ["sysclip.rs"]);
}

#[test]
fn a_test_sees_its_own_clipboard_and_no_other_thread_s() {
    assert_eq!(text(), None, "nothing of the user's");
    assert!(put("mine".into()));
    assert_eq!(text().as_deref(), Some("mine"));
    let other = std::thread::spawn(text).join().unwrap();
    assert_eq!(other, None);
}

#[test]
fn a_copy_lands_and_pastes_back() {
    let _g = crate::app::theme_test_guard();
    let mut app = CrewApp::default();
    app.copy_text("two words".into());
    assert_eq!(said(&app), Some("copied 9 chars"));
    app.input.focused = true;
    app.input.text.clear();
    app.paste();
    assert_eq!(app.input.text, "two words");
}

/// "copied" over a clipboard that took nothing sends you off to paste
/// whatever was there before.
#[test]
fn a_refused_copy_says_so_and_keeps_what_was_there() {
    let _g = crate::app::theme_test_guard();
    let mut app = CrewApp::default();
    put("older".into());
    refuse(true);
    app.copy_text("new".into());
    assert_eq!(said(&app), Some("clipboard unavailable"));
    app.set_status("");
    app.copy_cwd();
    assert_eq!(said(&app), Some("clipboard unavailable"));
    assert_eq!(text().as_deref(), Some("older"));
    refuse(false);
    app.copy_cwd();
    assert_eq!(text(), Some(app.cwd.display().to_string()));
}

/// The screen, the scrollback and a program's own copy each had a way in.
#[cfg(unix)]
#[test]
fn a_terminal_s_copies_go_through_the_door() {
    use crate::pointer::prog::app_tests::{app_with, feed, term_pane};
    let _g = crate::app::theme_test_guard();
    let mut app = app_with(vec![term_pane(None)], false, 0);
    feed(&mut app, 0, b"\x1b[2J\x1b[3J\x1b[Hone\r\ntwo");
    app.copy_screen();
    assert_eq!(text().as_deref(), Some("one\ntwo"));
    assert_eq!(said(&app), Some("copied 2 lines"));
    // …as does a program's own (OSC 52: "hi").
    feed(&mut app, 0, b"\x1b]52;c;aGk=\x07");
    app.serve_pane_clipboard();
    assert_eq!(text().as_deref(), Some("hi"));
    app.copy_scrollback();
    assert!(text().unwrap().contains("one\ntwo"));
    refuse(true);
    for copy in [CrewApp::copy_screen, CrewApp::copy_scrollback] {
        app.set_status("");
        copy(&mut app);
        assert_eq!(said(&app), Some("clipboard unavailable"));
    }
}

/// The chord and `/copy out`, all the way onto the clipboard.
#[cfg(unix)]
#[test]
fn both_ways_to_copy_output_reach_the_clipboard() {
    let _g = crate::app::theme_test_guard();
    let mut app = crate::fixwithsmith::tests::bare_app();
    crate::copyout::tests::ran(&mut app, "ls", &"beta\r\n".repeat(60));
    for copy in [CrewApp::copy_command_output, CrewApp::copy_last_output] {
        put(String::new());
        copy(&mut app);
        let got = text().unwrap();
        assert!(got.contains("beta"), "{got:?} / {:?}", said(&app));
    }
}
