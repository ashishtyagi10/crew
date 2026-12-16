//! The pane side of [`super`]: the 1 s refresh and the saver.
use super::tests::{good, owner, root_with, CWD};
use super::*;
use crate::resumetrust::fixture::{launch, U};

/// The cache empties when the switch is off or the pane runs something
/// other than claude, whatever it held.
#[test]
fn refresh_holds_nothing_unless_on_and_running_claude() {
    let d = root_with(&good());
    let mut p = crate::panerecord::tests::live("sleep 30", |_| true);
    let crate::pane::PaneContent::Terminal(t) = &mut p.content else {
        unreachable!()
    };
    let held = resume_of(d.path(), owner(launch(&["claude"]))).unwrap();
    t.cmd = Some("claude".into());
    t.claude_file = Some(held.clone());
    refresh(t, false, Some(d.path()));
    assert_eq!(t.claude_file, None, "off");
    t.claude_file = Some(held.clone());
    refresh(t, true, None);
    assert_eq!(t.claude_file, None, "no Claude Code folder");
    t.cmd = Some("sh".into());
    t.claude_file = Some(held);
    refresh(t, true, Some(d.path()));
    assert_eq!(t.claude_file, None, "not claude");
}

fn sig(app: &crate::app::CrewApp) -> u64 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    crate::sessionresumepick::signature(app, &app.panes[0], &mut h);
    h.finish()
}

/// A found session is saved like a reported one, and finding it (or a
/// new one after `/clear`) is a change the live save writes.
#[test]
fn the_saver_keeps_a_found_session() {
    let d = root_with(&good());
    let mut app = crate::app::CrewApp::default();
    app.panes
        .push(crate::panerecord::tests::live("sleep 30", |_| true));
    let none = sig(&app);
    assert_eq!(app.resume_picks(), vec![None]);
    let crate::pane::PaneContent::Terminal(t) = &mut app.panes[0].content else {
        unreachable!()
    };
    let mut f = resume_of(d.path(), owner(launch(&["claude", "--model", "opus"]))).unwrap();
    t.claude_file = Some(f.clone());
    let found = sig(&app);
    assert_ne!(found, none);
    let sr = app.resume_picks().remove(0).expect("saved");
    assert_eq!(sr.argv, ["claude", "--resume", U, "--model", "opus"]);
    assert_eq!(sr.asked, ["claude", "--resume", U]);
    assert_eq!(sr.cwd.as_deref(), Some(CWD));
    assert_eq!(sr.rule, "claude");

    f.id = "11111111-2222-3333-4444-555555555555".into();
    let crate::pane::PaneContent::Terminal(t) = &mut app.panes[0].content else {
        unreachable!()
    };
    t.claude_file = Some(f);
    assert_ne!(sig(&app), found, "a new session is a change");
}
