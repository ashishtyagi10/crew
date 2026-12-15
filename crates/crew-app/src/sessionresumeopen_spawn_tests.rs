//! `/restore` and `/restart` opening real panes: a user rule that runs a
//! harmless program, so nothing here can start a real agent.
use super::*;
use crate::resumetrust::fixture::s;

/// A rule of the user's that runs `/bin/echo <id>`: harmless to spawn.
#[cfg(unix)]
fn echo_cfg() -> ResumeConfig {
    let mut cfg = ResumeConfig::default();
    let rule: toml::Value = toml::from_str("command = [\"/bin/echo\", \"<id>\"]").unwrap();
    cfg.trust.insert("echo".into(), rule);
    cfg
}

#[cfg(unix)]
fn echo_pane(tried: bool) -> SavedPane {
    let dir = std::env::temp_dir().to_string_lossy().into_owned();
    SavedPane {
        label: Some("mine".into()),
        name: Some("my agent".into()),
        resume: Some(SavedResume {
            argv: s(&["/bin/echo", "abc"]),
            asked: s(&["/bin/echo", "abc"]),
            rule: "echo".into(),
            tried,
            ..Default::default()
        }),
        ..SavedPane::shell(dir)
    }
}

#[cfg(unix)]
#[test]
fn restore_resumes_a_trusted_pane_and_keeps_its_label_and_name() {
    let mut app = CrewApp::default();
    app.config.resume = echo_cfg();
    app.restore_from(vec![echo_pane(false)]);
    assert_eq!(app.panes.len(), 1);
    assert_eq!(app.panes[0].label.as_deref(), Some("mine"));
    assert_eq!(app.panes[0].name.as_deref(), Some("my agent"));
    assert!(app.resumed_again(app.panes[0].uid, &s(&["/bin/echo", "abc"])));
    let status = app.status.as_ref().map(|s| s.0.clone()).unwrap_or_default();
    assert_eq!(status, "restored 1 pane, 1 resumed");
}

#[cfg(unix)]
#[test]
fn a_tried_resume_opens_a_plain_shell() {
    let mut app = CrewApp::default();
    app.config.resume = echo_cfg();
    app.restore_from(vec![echo_pane(true)]);
    assert_eq!(app.panes.len(), 1);
    assert_ne!(app.panes[0].label.as_deref(), Some("mine"));
    assert!(app.resumed.is_empty());
    let status = app.status.as_ref().map(|s| s.0.clone()).unwrap_or_default();
    assert_eq!(status, "restored 1 pane, 0 resumed, 1 as shell (tried)");
}

/// A resumed program's first minute ending changes what a save records
/// (its `tried` mark comes off), so the autosave signature sees it.
#[cfg(unix)]
#[test]
fn the_end_of_a_resume_s_first_minute_is_a_change_to_save() {
    use std::hash::Hasher;
    let mut app = CrewApp::default();
    app.config.resume = echo_cfg();
    app.restore_from(vec![echo_pane(false)]);
    let sig = |app: &CrewApp| {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        crate::sessionresumepick::signature(app, &app.panes[0], &mut h);
        h.finish()
    };
    let fresh = sig(&app);
    app.resumed[0].at = Instant::now() - AGAIN;
    assert_ne!(sig(&app), fresh);
    assert!(!app.resumed_again(app.panes[0].uid, &s(&["/bin/echo", "abc"])));
}

/// On a real pty: the resumed command runs under the wrapper with each
/// word whole. `a;b c` is one argument, so `printf '%s|'` prints it with
/// one bar; read as shell source it would split, or run `b`.
#[cfg(unix)]
#[test]
fn a_resumed_word_with_shell_syntax_arrives_as_one_argument() {
    use std::time::Duration;
    let words = ["/usr/bin/printf", "[%s]|", "a;b c"];
    let mut cfg = ResumeConfig::default();
    let rule = format!("command = {words:?}");
    cfg.trust
        .insert("pf".into(), toml::from_str(&rule).unwrap());
    let mut app = CrewApp::default();
    app.config.resume = cfg;
    let mut sp = echo_pane(false);
    sp.resume = Some(SavedResume {
        argv: s(&words),
        asked: s(&words),
        rule: "pf".into(),
        ..Default::default()
    });
    app.restore_from(vec![sp]);
    assert_eq!(app.resumed.len(), 1, "{:?}", app.status);
    let PaneContent::Terminal(t) = &mut app.panes[0].content else {
        unreachable!()
    };
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut seen = false;
    while !seen && Instant::now() < deadline {
        t.pty.try_read();
        seen = crate::panerecord::tests::screen_has(t, "[a;b c]|");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(seen, "the command did not print its one argument");
}

/// `/restart` reopens shells even from a snapshot that names a resume.
#[cfg(unix)]
#[test]
fn a_restart_never_resumes() {
    let mut app = CrewApp::default();
    app.config.resume = echo_cfg();
    let win = crate::restartsnap::Win {
        focus: None,
        panes: vec![echo_pane(false)],
    };
    assert_eq!(app.resume_window(win), 1);
    assert!(app.resumed.is_empty());
}
