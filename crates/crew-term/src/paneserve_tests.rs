//! Real programs behind a real socket, with a client that has nothing else.
use super::*;
use crate::panethread::tests::host;
use crate::{read_event, write_input, GridSize, HeadlessTerm, PaneEvent, TermModel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const SIZE: GridSize = GridSize { cols: 60, rows: 12 };
const LONG: Duration = Duration::from_secs(20);

fn text(mut cs: Vec<crate::RenderCell>) -> String {
    cs.sort_by_key(|c| (c.row, c.col));
    cs.iter().map(|c| c.c).collect()
}

fn wait_for(what: &str, done: impl Fn() -> bool) {
    let end = Instant::now() + LONG;
    while !done() {
        assert!(Instant::now() < end, "waited for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

struct Remote {
    stream: UnixStream,
    core: HeadlessTerm,
    snaps: usize,
    /// Bytes of live output received.
    out: usize,
    served: JoinHandle<Result<()>>,
}

impl Remote {
    fn join(pane: &PaneHandle) -> Self {
        let (stream, theirs) = UnixStream::pair().unwrap();
        // What the daemon's request reader leaves on a socket it hands over.
        let short = Some(Duration::from_millis(50));
        theirs.set_read_timeout(short).unwrap();
        stream.set_read_timeout(Some(LONG)).unwrap();
        let pane = pane.clone();
        let served = std::thread::spawn(move || serve(&pane, theirs.try_clone().unwrap(), theirs));
        Self {
            stream,
            core: HeadlessTerm::new(SIZE),
            snaps: 0,
            out: 0,
            served,
        }
    }

    fn step(&mut self) {
        let ev = read_event(&mut self.stream)
            .expect("a frame")
            .expect("one more");
        match ev {
            PaneEvent::Snapshot { size, snap } => {
                self.core = HeadlessTerm::new(size);
                self.core.feed(&snap.bytes);
                self.snaps += 1;
            }
            PaneEvent::Output(b) => {
                self.core.feed(&b);
                self.out += b.len();
            }
            PaneEvent::Resized(size) => self.core.resize(size),
            PaneEvent::Exited => {}
        }
    }

    fn screen(&self) -> String {
        text(self.core.cells(false))
    }

    /// Read until the screen shows `want`, the last thing the program prints
    /// before it waits; then nothing is under way and the cores must agree.
    fn read_to(&mut self, pane: &PaneHandle, want: &str) {
        while !self.screen().contains(want) {
            self.step();
        }
        let theirs = pane.look(|p| p.pty().core.snap_state()).unwrap();
        assert_eq!(self.core.snap_state(), theirs, "level at {want:?}");
    }

    fn send(&mut self, input: PaneInput) {
        write_input(&mut self.stream, &input).unwrap();
    }

    fn keys(&mut self, s: &str) {
        self.send(PaneInput::Keys(s.into()));
    }
}

/// The plan's exit test for step 3, over its socket: one client leaves, the
/// program goes on alone, and the next finds the same process and screen.
#[test]
fn a_pane_is_left_and_rejoined_over_a_socket() {
    let p = host(
        "echo first:$$.; read a; echo alone:$$.; sleep 2; echo later.; read b; \
         echo size:$(stty size | tr ' ' x).; read c",
        1 << 20,
    );
    let pid = p.look(|p| p.pty().shell_pid()).flatten().unwrap();
    let mut a = Remote::join(&p);
    a.read_to(&p, &format!("first:{pid}."));
    a.keys("\n");
    a.read_to(&p, &format!("alone:{pid}."));
    drop(a.stream);
    assert!(a.served.join().unwrap().is_ok(), "leaving is not an error");

    wait_for("a program nobody watches", || {
        let screen = p.look(|p| text(p.pty().cells(false)));
        screen.unwrap().contains("later.")
    });
    let mut b = Remote::join(&p);
    b.read_to(&p, "later.");
    assert!(b.screen().contains(&format!("alone:{pid}.")));
    assert_eq!((b.snaps, b.out), (1, 0), "printed while nobody watched");
    b.send(PaneInput::Resize(GridSize { cols: 41, rows: 9 }));
    b.keys("\n");
    b.read_to(&p, "size:9x41.");
    assert_eq!(b.snaps, 1);
    p.close();
    while let Ok(Some(_)) = read_event(&mut b.stream) {}
    assert!(b.served.join().unwrap().is_ok(), "a closed pane hangs up");
}

/// A client that stops reading is owed a bounded queue and one snapshot,
/// however much is printed, and the client beside it misses nothing.
#[test]
fn a_client_that_stops_reading_catches_up_with_one_snapshot() {
    const CAP: usize = 512 << 10;
    let p = host(
        "echo go.; read a; head -c 5000000 /dev/zero | tr '\\0' x; echo; echo done.; read b",
        CAP,
    );
    let (mut slow, mut live) = (Remote::join(&p), Remote::join(&p));
    slow.read_to(&p, "go.");
    live.read_to(&p, "go.");
    live.keys("\n");
    live.read_to(&p, "done.");
    slow.read_to(&p, "done.");
    // One to attach and one to catch up; a writer starved by a busy machine
    // may fall behind once more before it blocks.
    assert!((2..=3).contains(&slow.snaps), "{} snapshots", slow.snaps);
    assert!(slow.out < 3 * CAP, "kept {} bytes for it", slow.out);
    p.close();
}

/// The writer is stuck in a write, not waiting to be told: it has to be
/// cut off when the pane closes, and when the client is thrown out.
#[test]
fn a_client_that_is_not_reading_is_still_hung_up_on() {
    for close in [true, false] {
        let p = host("yes flood", 64 << 10);
        let mut c = Remote::join(&p);
        std::thread::sleep(Duration::from_millis(200));
        match close {
            true => p.close(),
            false => c.stream.write_all(b"nonsense").unwrap(),
        }
        wait_for("the hang-up", || c.served.is_finished());
        p.close();
    }
}

/// Keys go around the output: a program that floods can still be stopped,
/// by a client that is not reading what it prints.
#[test]
fn ctrl_c_gets_past_a_flood() {
    let p = host(
        "trap 'n=1' INT; echo go.; read a; yes flood; stty -echo; echo; echo stopped.; read b",
        64 << 10,
    );
    let mut c = Remote::join(&p);
    c.read_to(&p, "go.");
    c.keys("\n");
    while !c.screen().contains("flood") {
        c.step();
    }
    std::thread::sleep(Duration::from_millis(100));
    c.keys("\x03");
    c.read_to(&p, "stopped.");
    p.close();
}

#[test]
fn a_client_that_talks_nonsense_is_dropped_and_the_program_is_not() {
    let p = host("echo up.; read a", 1 << 20);
    let mut c = Remote::join(&p);
    c.read_to(&p, "up.");
    c.stream.write_all(b"GET / HTTP/1.1\r\n\r\n").unwrap();
    let e = c.served.join().unwrap().unwrap_err();
    assert_eq!(e.kind(), std::io::ErrorKind::InvalidData);
    Remote::join(&p).read_to(&p, "up.");
    p.close();
}

/// What the hop costs a keystroke.
#[path = "paneechotime_tests.rs"]
mod echotime;
