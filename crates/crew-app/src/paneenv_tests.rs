use super::*;

#[test]
fn the_default_instance_exports_no_instance_name() {
    let names = |v: Vec<(String, String)>| v.into_iter().map(|(k, _)| k).collect::<Vec<_>>();
    assert_eq!(names(vars_for(4, None, "/s")), ["CREW_PANE", "CREW_SOCKET"]);
    assert_eq!(
        names(vars_for(4, Some(""), "/s")),
        ["CREW_PANE", "CREW_SOCKET"]
    );
    let v = vars_for(4, Some("work"), "/s");
    assert!(
        v.contains(&("CREW_INSTANCE".into(), "work".into())),
        "{v:?}"
    );
    assert!(v.contains(&("CREW_PANE".into(), "pane:4".into())), "{v:?}");
}

/// What the shell in `pane` printed, read off its grid after it settles. Blank
/// cells are not drawn, so spaces vanish: `want` is compared without them.
#[cfg(unix)]
fn screen_of(pane: &mut crate::pane::Pane, want: &str) -> String {
    use crew_term::TermModel;
    use std::time::{Duration, Instant};
    let want: String = want.split_whitespace().collect();
    let want = want.as_str();
    let crate::pane::PaneContent::Terminal(t) = &mut pane.content else {
        unreachable!("a terminal pane")
    };
    let text = |t: &crew_term::PtyTerm| {
        let mut cs = t.cells(true);
        cs.sort_by_key(|c| (c.row, c.col));
        cs.iter().map(|c| c.c).collect::<String>()
    };
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end && !text(&t.pty).contains(want) {
        t.pty.try_read();
        std::thread::sleep(Duration::from_millis(20));
    }
    text(&t.pty)
}

/// The printf that shows what the shell was told. The input echo carries the
/// literal `$CREW_PANE`, never `pane:`, so only the shell's answer can match.
#[cfg(unix)]
const SHOW: &str = r#"printf '<%s|%s>' "$CREW_PANE" "$CREW_SOCKET""#;

/// A wide grid, so the socket path stays on one row.
#[cfg(unix)]
const WIDE: crew_term::GridSize = crew_term::GridSize {
    cols: 300,
    rows: 10,
};

/// A shell pane's shell really sees its own uid and this crew's socket:
/// read from the screen, not from the env list we built.
#[cfg(unix)]
#[test]
fn a_shell_pane_is_told_its_uid_and_socket() {
    use std::io::Write;
    let mut pane = crate::pane::spawn_pane("/bin/sh", "/bin/sh", WIDE, None).unwrap();
    let want = format!(
        "<pane:{}|{}>",
        pane.uid,
        crate::ipc::socket_path().to_string_lossy()
    );
    if let crate::pane::PaneContent::Terminal(t) = &mut pane.content {
        t.input.write_all(format!("{SHOW}\n").as_bytes()).unwrap();
        t.input.flush().unwrap();
    }
    let seen = screen_of(&mut pane, &want);
    let want: String = want.split_whitespace().collect();
    assert!(
        seen.contains(&want),
        "want {want:?} on screen, got {seen:?}"
    );
}

/// A labelled run pane (`/run`, agents) is told the uid the pane carries.
#[cfg(unix)]
#[test]
fn a_run_pane_is_told_the_uid_it_carries() {
    let mut app = crate::app::CrewApp::default();
    app.spawn_labeled_terminal(
        "/bin/sh",
        &["-c".to_string(), format!("{SHOW}; sleep 5")],
        "env".to_string(),
    );
    let pane = app.panes.last_mut().expect("the pane opened");
    let want = format!("<pane:{}|", pane.uid);
    let seen = screen_of(pane, &want);
    assert!(
        seen.contains(&want),
        "want {want:?} on screen, got {seen:?}"
    );
}
