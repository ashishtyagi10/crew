//! Only a far machine gets a badge, and only clean text reaches the legend.
use super::*;

#[test]
fn this_machine_is_never_badged() {
    let me = "Ashs-MacBook-Pro.local";
    assert_eq!(remote_of("Ashs-MacBook-Pro.local", me), None);
    assert_eq!(remote_of("ashs-macbook-pro", me), None, "suffix and case");
    // A prompt's short name against the system's full one, and the other way round.
    assert_eq!(remote_of("mbp", "mbp.corp.example.com"), None);
    assert_eq!(remote_of("mbp.corp.example.com", "mbp"), None);
    assert_eq!(remote_of("localhost", me), None);
    assert_eq!(remote_of("LOCALHOST", me), None);
    assert_eq!(remote_of("", me), None);
}

#[test]
fn another_machine_leads_the_legend() {
    assert_eq!(remote_of("build-box", "mbp"), Some("build-box".into()));
    assert_eq!(
        remote_of("web-1.prod", "mbp.local"),
        Some("web-1.prod".into())
    );
}

#[test]
fn a_program_cannot_make_the_badge_lie_or_sprawl() {
    // A right-to-left override would draw `prod` as something else; it goes.
    assert_eq!(
        remote_of("\u{202e}dorp\u{200b}", "mbp"),
        Some("dorp".into())
    );
    assert_eq!(remote_of("a\x1b[31mb", "mbp"), Some("a[31mb".into()));
    assert_eq!(
        remote_of("\u{200b}\u{feff}", "mbp"),
        None,
        "nothing visible"
    );
    let long = "x".repeat(60);
    let badge = remote_of(&long, "mbp").unwrap();
    assert_eq!(badge.chars().count(), MAX);
    assert!(badge.ends_with('\u{2026}'));
}

/// End to end: a shell whose OSC 7 names a far machine gets the badge in front of its legend,
/// and loses it when the next report comes from this one.
#[cfg(unix)]
#[test]
fn a_shell_over_ssh_says_where_it_is() {
    use crew_term::TermModel;
    let grid = crew_term::GridSize { cols: 40, rows: 10 };
    let mut pane = crate::pane::spawn_pane("sh", "sh", grid, None).unwrap();
    pane.dir = Some("/srv/app".into());
    let feed = |pane: &mut Pane, bytes: &[u8]| {
        let crate::pane::PaneContent::Terminal(t) = &mut pane.content else {
            panic!("a shell pane");
        };
        t.cmd = None;
        t.pty.feed(bytes);
    };
    feed(&mut pane, b"\x1b]7;file://build-box/srv/app\x07");
    assert_eq!(pane.title_text(), "build-box: app");
    feed(&mut pane, b"\x1b]7;file://localhost/srv/app\x07");
    assert_eq!(pane.title_text(), "app");
}
