//! `events`' polling loop against a real socket.
use super::*;
use crate::paneevents::Kind;

fn line_of(args: &[&str]) -> Line {
    crate::panecli::parse(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>()).unwrap()
}

fn ev(seq: u64, kind: Kind) -> PaneEvent {
    PaneEvent {
        seq,
        ms: 0,
        pane: "pane:9".into(),
        kind,
    }
}

type Seen = Vec<(Option<u64>, Option<String>, bool)>;

/// A crew answering each request in turn with `replies`; what each asked.
fn serve(tag: &str, replies: Vec<Reply>) -> (std::path::PathBuf, std::thread::JoinHandle<Seen>) {
    let path = std::env::temp_dir().join(format!("crew-events-{tag}-{}.sock", std::process::id()));
    let handle = crate::ipc::spawn_at(path.clone()).expect("bind");
    let server = std::thread::spawn(move || {
        let mut seen = Vec::new();
        for reply in replies {
            let inc = handle.rx.recv_timeout(Duration::from_secs(5)).unwrap();
            let Request::PaneEvents {
                after, pane, all, ..
            } = inc.req
            else {
                panic!("want PaneEvents, got {:?}", inc.req);
            };
            seen.push((after, pane, all));
            inc.reply.send(reply).unwrap();
        }
        seen
    });
    (path, server)
}

fn page(events: Vec<PaneEvent>, next: u64) -> Reply {
    Reply::PaneEvents {
        pane: Some("pane:9".into()),
        events,
        next,
        dropped: 0,
    }
}

/// The first poll starts at the head; later ones carry the cursor and the
/// `pane:N` the label resolved to, so the stream outlives the label.
#[test]
fn follows_the_resolved_pane_from_the_cursor() {
    let replies = vec![
        page(Vec::new(), 4),
        page(vec![ev(5, Kind::Bell)], 5),
        page(Vec::new(), 5),
    ];
    let (path, server) = serve("follow", replies);
    let mut out = Vec::new();
    let l = line_of(&["events", "-p", "tests", "--json"]);
    assert_eq!(follow(&path, &l, &mut out, Some(3)), 0);
    let seen = server.join().unwrap();
    let p9 = Some("pane:9".to_string());
    assert_eq!(
        seen,
        vec![
            (None, Some("tests".into()), false),
            (Some(4), p9.clone(), false),
            (Some(5), p9, false),
        ]
    );
    let text = String::from_utf8(out).unwrap();
    assert_eq!(
        text,
        "{\"seq\":5,\"ms\":0,\"pane\":\"pane:9\",\"type\":\"bell\"}\n"
    );
}

/// An unknown pane ends the stream with 3, as every `crew pane` verb does.
#[test]
fn an_unknown_pane_exits_3() {
    let no = Reply::NoPane {
        message: "no pane `x`".into(),
        candidates: Vec::new(),
    };
    let (path, server) = serve("nopane", vec![no]);
    let l = line_of(&["events", "-p", "x"]);
    assert_eq!(follow(&path, &l, &mut Vec::new(), None), 3);
    server.join().unwrap();
}

/// `| head -1` closing the pipe ends the stream quietly, without a panic.
#[test]
fn a_closed_stdout_ends_quietly() {
    struct Shut;
    impl Write for Shut {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let (path, server) = serve("pipe", vec![page(vec![ev(1, Kind::Bell)], 1)]);
    let l = line_of(&["events"]);
    assert_eq!(follow(&path, &l, &mut Shut, None), 0);
    server.join().unwrap();
}

#[test]
fn a_line_reads_as_words() {
    let cmd = "cargo test".to_string();
    let e = ev(
        2,
        Kind::CommandFinished {
            cmd: Some(cmd),
            code: Some(1),
        },
    );
    assert_eq!(
        line(&e),
        "pane:9 command_finished cmd=\"cargo test\" code=1"
    );
    assert_eq!(line(&ev(3, Kind::Bell)), "pane:9 bell");
}
