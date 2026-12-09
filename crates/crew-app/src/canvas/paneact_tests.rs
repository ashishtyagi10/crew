//! `crew pane send|keys|capture` end to end on a real shell, through the
//! same `route_request` the socket feeds.
use super::tests::{ask, crew_of};
use crate::ipc_types::Reply;
use crate::pane::PaneContent;
use crate::paneops::{CaptureWhat, PaneAct};
use crew_term::GridSize;

use super::Crew;

/// Capture the screen until it shows `want` (spaces dropped from neither).
fn screen_until(crew: &mut Crew, id: &str, want: &str) -> String {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        if let PaneContent::Terminal(t) = &mut crew.canvases[0].panes[0].content {
            t.pty.try_read();
        }
        let got = match ask(
            crew,
            Some(id),
            PaneAct::Capture {
                what: CaptureWhat::Screen,
                unwrap: false,
            },
        ) {
            Reply::Text { text, .. } => text,
            other => panic!("want Text, got {other:?}"),
        };
        if got.contains(want) || std::time::Instant::now() > end {
            return got;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
}

/// `send --submit` runs a line in a real shell, `keys` types one key by key,
/// and `capture` reads both back off the screen, spaces kept.
#[test]
fn send_and_keys_run_in_a_real_shell_and_capture_reads_them() {
    let grid = GridSize {
        cols: 100,
        rows: 20,
    };
    let sh = crate::pane::spawn_pane("/bin/sh", "/bin/sh", grid, None).unwrap();
    let id = crate::paneaddr::format(sh.uid);
    let mut crew = crew_of(vec![vec![sh]]);
    let send = PaneAct::Send {
        text: "printf 'a  b%s\\n' SENT".into(),
        submit: true,
    };
    assert_eq!(
        ask(&mut crew, Some(&id), send),
        Reply::Done { pane: id.clone() }
    );
    let seen = screen_until(&mut crew, &id, "a  bSENT");
    assert!(seen.contains("a  bSENT"), "{seen:?}");
    let keys: Vec<String> = ["e", "c", "h", "o", "space", "K", "Y", "enter"]
        .map(String::from)
        .to_vec();
    assert_eq!(
        ask(&mut crew, Some(&id), PaneAct::Keys { keys }),
        Reply::Done { pane: id.clone() }
    );
    let seen = screen_until(&mut crew, &id, "\nKY");
    assert!(seen.contains("\nKY"), "{seen:?}");
}

/// A writer that keeps what it is given.
#[derive(Clone, Default)]
struct Sink(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Sink {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The bytes one act writes to a real pty pane whose program `modes` set.
fn written(modes: &[u8], act: PaneAct) -> Vec<u8> {
    use crew_term::TermModel;
    let grid = GridSize { cols: 40, rows: 5 };
    let mut sh = crate::pane::spawn_pane("/bin/sh", "/bin/sh", grid, None).unwrap();
    let sink = Sink::default();
    if let PaneContent::Terminal(t) = &mut sh.content {
        t.pty.feed(modes);
        t.input = Box::new(sink.clone());
    }
    let mut crew = crew_of(vec![vec![sh]]);
    crew.canvases[0].focused = 0;
    let _ = ask(&mut crew, None, act);
    let out = sink.0.lock().unwrap().clone();
    out
}

/// `--submit` is one paste then Enter: bracketed only when the program asked;
/// without `--submit` the bytes go raw, control characters and all.
#[test]
fn submit_brackets_the_paste_only_when_asked_and_plain_send_is_raw() {
    let submit = || PaneAct::Send {
        text: "a\nb".into(),
        submit: true,
    };
    assert_eq!(
        written(b"\x1b[?2004h", submit()),
        b"\x1b[200~a\rb\x1b[201~\r"
    );
    assert_eq!(written(b"", submit()), b"a\rb\r");
    let raw = PaneAct::Send {
        text: "x\x03".into(),
        submit: false,
    };
    assert_eq!(written(b"\x1b[?2004h", raw), b"x\x03");
}

/// Keys follow the program's modes: DECCKM turns `up` into `ESC O A`.
#[test]
fn keys_follow_the_programs_cursor_mode() {
    let up = || PaneAct::Keys {
        keys: vec!["up".into()],
    };
    assert_eq!(written(b"", up()), b"\x1b[A");
    assert_eq!(written(b"\x1b[?1h", up()), b"\x1bOA");
}

/// The screen is the live one even when the user scrolled up, and the view
/// is put back where they left it.
#[test]
fn capture_reads_the_live_screen_from_a_scrolled_up_pane() {
    let grid = GridSize { cols: 60, rows: 8 };
    let sh = crate::pane::spawn_pane("/bin/sh", "/bin/sh", grid, None).unwrap();
    let id = crate::paneaddr::format(sh.uid);
    let mut crew = crew_of(vec![vec![sh]]);
    let send = PaneAct::Send {
        text: "i=0; while [ $i -lt 40 ]; do i=$((i+1)); echo L$i; done; echo LAST".into(),
        submit: true,
    };
    ask(&mut crew, Some(&id), send);
    let seen = screen_until(&mut crew, &id, "\nLAST");
    assert!(seen.contains("\nLAST"), "{seen:?}");
    let PaneContent::Terminal(t) = &mut crew.canvases[0].panes[0].content else {
        unreachable!()
    };
    t.pty.scroll(10);
    let held = t.pty.display_offset();
    assert!(held > 0, "the test needs a scrolled-up view");
    let got = match ask(
        &mut crew,
        Some(&id),
        PaneAct::Capture {
            what: CaptureWhat::Screen,
            unwrap: false,
        },
    ) {
        Reply::Text { text, .. } => text,
        other => panic!("want Text, got {other:?}"),
    };
    assert!(
        got.contains("\nLAST"),
        "the live screen, not history: {got:?}"
    );
    let PaneContent::Terminal(t) = &crew.canvases[0].panes[0].content else {
        unreachable!()
    };
    assert_eq!(t.pty.display_offset(), held, "the view is put back");
}
