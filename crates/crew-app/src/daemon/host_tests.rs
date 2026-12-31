//! Real programs behind a real endpoint, with a client that has nothing else.
use super::rig::{rig, running, wait_for, LONG};
use crate::ipc_types::Reply;
use crew_term::{write_input, GridSize, PaneEvent, PaneInput, PtyTerm, TermModel, PANE_STREAM_V};
use std::io::Write;
use std::time::{Duration, Instant};

#[test]
fn a_terminal_outlives_its_client_and_the_next_one_finds_it_as_it_is() {
    let r = rig("again");
    let pane = r.sh("echo up; read a; echo got-$a; read b; echo bye-$b");
    let mut one = r.attach(&pane, b"");
    one.read_to("up");
    one.keys("one\n");
    one.read_to("got-one");
    let was = r.list();
    drop(one);

    let mut two = r.attach(&pane, b"");
    assert!(matches!(two.next(), Some(PaneEvent::Snapshot { .. })));
    assert!(two.screen().contains("got-one"), "{:?}", two.screen());
    let now = r.list();
    assert_eq!(was, now, "the same program, in the same pane");
    assert!(now[0].alive && running(now[0].pid.unwrap()));

    two.keys("two\n");
    two.read_to("bye-two");
    while two.next().expect("told before it is hung up on") != PaneEvent::Exited {}
    // It ended by itself: still listed, with its screen, until closed.
    assert!(!r.list()[0].alive);
    r.attach(&pane, b"").read_to("bye-two");
    let ended = Reply::Closed {
        id: pane.clone(),
        was_alive: false,
    };
    assert_eq!(r.close(&pane), ended);
    assert_eq!(r.list(), []);
    assert!(matches!(r.close(&pane), Reply::Failed { .. }));
}

/// The app's own kind of terminal on the daemon's own door (step 4a).
#[test]
fn a_terminal_of_the_app_shows_a_hosted_program_and_leaves_it_running() {
    let r = rig("term");
    let pane = r.sh("echo up; read a; echo got-$a-$(stty size | tr ' ' x); read b");
    let pid = r.list()[0].pid;
    let shows = |t: &mut PtyTerm, want: &str| {
        let end = Instant::now() + LONG;
        loop {
            t.try_read();
            let mut cells = t.cells(false);
            cells.sort_by_key(|c| (c.row, c.col));
            let screen: String = cells.iter().map(|c| c.c).collect();
            if screen.contains(want) {
                return;
            }
            assert!(Instant::now() < end, "no {want:?} in {screen:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let mut one = r.attach(&pane, b"").terminal(pid);
    shows(&mut one, "up");
    one.resize(GridSize { cols: 44, rows: 9 });
    one.writer().write_all(b"it\n").unwrap();
    shows(&mut one, "got-it-9x44");
    drop(one);
    assert!(r.list()[0].alive && running(pid.unwrap()));
    shows(&mut r.attach(&pane, b"").terminal(pid), "got-it-9x44");
    r.close(&pane);
}

/// The line reader that takes the hello may take what follows it as well.
#[test]
fn keys_sent_with_the_hello_are_typed() {
    let r = rig("early");
    let pane = r.sh("read a; echo got-$a; read b");
    let mut keys = Vec::new();
    write_input(&mut keys, &PaneInput::Keys(b"early\n".to_vec())).unwrap();
    r.attach(&pane, &keys).read_to("got-early");
    r.close(&pane);
}

#[test]
fn closing_ends_the_program_and_hangs_up_on_whoever_watches() {
    let r = rig("close");
    let (pane, other) = (r.sh("echo up; read a"), r.sh("read a"));
    let mut c = r.attach(&pane, b"");
    c.read_to("up");
    let pids: Vec<u32> = r.list().iter().map(|h| h.pid.unwrap()).collect();
    let id = pane.clone();
    let was_alive = true;
    assert_eq!(r.close(&pane), Reply::Closed { id, was_alive });
    while c.next().is_some() {}
    wait_for("the program to go", || !running(pids[0]));
    assert!(running(pids[1]), "the other pane goes on");
    assert_eq!(r.list().len(), 1);
    r.close(&other);
}

#[test]
fn a_program_starts_where_it_was_asked_to_and_claims_no_pane_of_the_app() {
    let r = rig("env");
    let dir = std::env::temp_dir().canonicalize().unwrap();
    let script = r#"echo "<$CREW_PANE>"; [ "$PWD" = "$0" ] && echo there; read a"#;
    let home = dirs::home_dir().unwrap().canonicalize().unwrap();
    for (cwd, want) in [(Some(&dir), &dir), (None, &home)] {
        let cwd = cwd.map(|d| d.display().to_string());
        let want = want.display().to_string();
        let Reply::Done { pane } = r.open_sized(&["/bin/sh", "-c", script, &want], cwd, 60) else {
            panic!("not opened");
        };
        let mut c = r.attach(&pane, b"");
        // What this test inherited itself, and nothing of the daemon's.
        let own = std::env::var("CREW_PANE").unwrap_or_default();
        c.read_to(&format!("<{own}>"));
        c.read_to("there");
        assert_eq!(r.list().last().unwrap().label, "sh");
        r.close(&pane);
    }
}

#[test]
fn what_cannot_be_hosted_or_joined_is_refused_by_name() {
    let r = rig("no");
    let failed = |reply: Reply, says: &str| match reply {
        Reply::Failed { message } => assert!(message.contains(says), "{message}"),
        other => panic!("not refused: {other:?}"),
    };
    // One column panics the core on the first wide character.
    failed(r.open_sized(&["/bin/sh"], None, 1), "1x12");
    failed(r.open_sized(&["/no/such/program"], None, 60), "start");
    for dir in ["/no/such/dir", "."] {
        let reply = r.open_sized(&["/bin/sh"], Some(dir.into()), 60);
        failed(reply, "no such directory");
    }
    assert_eq!(r.list(), []);
    failed(r.hello("pane:999999", PANE_STREAM_V, b"").0, "pane:999999");
    let pane = r.sh("read a");
    failed(r.hello(&pane, PANE_STREAM_V + 1, b"").0, "version");
    r.close(&pane);
}

/// No program named: the user's own shell, as a new pane in the app gets.
#[test]
fn an_empty_command_is_a_shell() {
    let r = rig("shell");
    let Reply::Done { pane } = r.open_sized(&[], None, 60) else {
        panic!("not opened");
    };
    let card = &r.list()[0];
    assert!(card.alive && card.label == "shell", "{card:?}");
    r.close(&pane);
}

/// Typing into a terminal is running commands as this user.
#[test]
fn only_the_user_can_open_the_endpoint() {
    let r = rig("mode");
    let meta = std::fs::metadata(&r.path).unwrap();
    let mode = std::os::unix::fs::PermissionsExt::mode(&meta.permissions());
    assert_eq!(mode & 0o777, 0o600);
}
