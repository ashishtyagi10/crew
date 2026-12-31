//! What a view sends, how it takes what it is sent, and how it ends.
use super::*;
use crate::{write_event, HeadlessTerm};

/// Keys, a focus report and resizes from the window's thread, all at once:
/// one torn frame and the server hangs up.
#[test]
fn what_is_sent_together_arrives_whole() {
    let p = host(
        "stty raw -echo; printf '\\033[?1004h'; echo up.; n=$(head -c 200597 | tr -cd x | wc -c); \
         echo all:$((n)).; exec sleep 9",
        1 << 20,
    );
    let mut v = view(&p);
    v.read_to(&p, "up.");
    let mut typist = v.pty.writer();
    let typing = std::thread::spawn(move || {
        (0..100).for_each(|_| typist.write_all(&[b'x'; 2000]).unwrap());
    });
    for i in 0..200u16 {
        let cols = 50 + i % 7;
        v.pty.resize(GridSize { cols, rows: 12 });
        v.pty.report_focus(i % 2 == 0);
        v.pty.try_read();
    }
    typing.join().unwrap();
    // The x's, and 199 focus reports: the first is only noted.
    v.until("the count", |p| text(p).contains("all:200000."));
    assert!(!v.served.is_finished(), "still attached");
    p.close();
}

#[test]
fn a_program_that_ends_and_a_server_that_goes_both_end_the_view() {
    let p = host("echo bye.; read a", 1 << 20);
    let mut v = view(&p);
    v.read_to(&p, "bye.");
    assert!(!v.pty.exited());
    v.keys("\n");
    v.until("the end of the program", PtyTerm::exited);
    assert!(text(&v.pty).contains("bye."), "its last screen stays");
    p.close();

    let p = host("echo up.; read a", 1 << 20);
    let mut v = view(&p);
    v.read_to(&p, "up.");
    p.close();
    v.until("the end of the server", PtyTerm::exited);
}

/// A child's own status is not known here: the run ends without one, at once
/// and not after a wait for a child that is not ours.
#[test]
fn a_run_ends_without_a_code() {
    let p = host("echo up.; read a; exit 3", 1 << 20);
    let mut v = view(&p);
    v.pty.watch_exit();
    v.read_to(&p, "up.");
    assert_eq!(v.pty.run_state(), Some(crate::RunState::Running));
    v.keys("\n");
    v.until("the end", PtyTerm::exited);
    assert_eq!(v.pty.run_state(), Some(crate::RunState::Ended(None)));
}

/// A word the pane already shows is not one it printed just now: no alert for
/// it on attach, and no answer in it for whoever is waiting for one.
#[test]
fn what_a_pane_already_shows_is_not_news() {
    let p = host("echo old.; read a; echo new.; read b", 1 << 20);
    wait_for("the program", || {
        p.look(|p| text(p.pty()).contains("old.")).unwrap()
    });
    let mut v = view(&p);
    v.pty.set_watch_patterns(&["old.".into(), "new.".into()]);
    v.pty.start_capture();
    v.read_to(&p, "old.");
    assert_eq!(v.pty.take_matches(), Vec::<String>::new());
    assert_eq!(v.pty.take_capture(), "");
    v.keys("\n");
    v.read_to(&p, "new.");
    assert_eq!(v.pty.take_matches(), ["new."]);
    p.close();
}

/// However large the server's batch, the queue here is counted in pieces.
#[test]
fn a_large_batch_is_queued_in_pieces_and_whole() {
    let sent: Vec<u8> = (0..100_000u32).map(|i| i as u8).collect();
    let mut wire = Vec::new();
    write_event(&mut wire, &PaneEvent::Output(sent.clone().into())).unwrap();
    write_event(&mut wire, &PaneEvent::Exited).unwrap();
    let (tx, rx) = sync_channel(CHANNEL_CAP);
    forward(&wire[..], &tx, &Default::default());
    drop(tx);
    let mut got: Vec<PaneEvent> = rx.iter().collect();
    assert_eq!(got.pop(), Some(PaneEvent::Exited));
    let pieces: Vec<&[u8]> = got
        .iter()
        .map(|ev| match ev {
            PaneEvent::Output(b) => &b[..],
            other => panic!("{other:?}"),
        })
        .collect();
    assert!(pieces.iter().all(|b| b.len() <= PIECE));
    assert_eq!(pieces.concat(), sent);
}

/// Line numbers go on from the old terminal's, whichever screen it was on, so
/// none the app holds names a new line; and the size is the snapshot's.
#[test]
fn a_restart_takes_the_snapshots_size_and_numbers_its_lines_after_the_old() {
    let small = GridSize { cols: 30, rows: 5 };
    let mut there = HeadlessTerm::new(small);
    there.feed(b"one\r\ntwo\r\nthree");
    let snap = there.snapshot(1 << 20, b"");
    for enter in ["", "\x1b[?1049h"] {
        let mut core = TermCore::new(SIZE);
        core.feed("line\r\n".repeat(40).as_bytes());
        core.feed(enter.as_bytes());
        let held = core.shell_lines();
        assert_eq!(held, 41);
        core.restart(small, &snap.bytes);
        assert_eq!(core.screen_line(), held, "after {enter:?}");
        assert_eq!(core.snap_state(), there.snap_state());
    }
}
