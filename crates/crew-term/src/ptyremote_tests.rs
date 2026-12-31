//! Real programs behind the server's own half of the stream, seen through a
//! terminal like the app's.
use super::*;
use crate::panethread::tests::host;
use crate::{serve_pane, PaneHandle, TextRead};
use std::io::BufReader;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const SIZE: GridSize = GridSize { cols: 60, rows: 12 };
const LONG: Duration = Duration::from_secs(60);

struct View {
    pty: PtyTerm,
    served: JoinHandle<Result<()>>,
}

fn view(pane: &PaneHandle) -> View {
    let (ours, theirs) = UnixStream::pair().unwrap();
    // What dialling leaves on a socket: a quiet program must outlast it.
    let short = Some(Duration::from_millis(50));
    ours.set_read_timeout(short).unwrap();
    let pid = pane.look(|p| p.pty().shell_pid()).unwrap();
    let pane = pane.clone();
    let served = std::thread::spawn(move || serve_pane(&pane, theirs.try_clone().unwrap(), theirs));
    let from = BufReader::new(ours.try_clone().unwrap());
    let pty = PtyTerm::remote(from, ours, SIZE, pid).unwrap();
    View { pty, served }
}

fn text(pty: &PtyTerm) -> String {
    pty.buffer_text(TextRead {
        history: true,
        unwrap: true,
        cap: 200,
    })
    .0
}

fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + LONG;
    while !done() {
        assert!(Instant::now() < end, "waited for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

impl View {
    fn until(&mut self, what: &str, done: impl Fn(&PtyTerm) -> bool) {
        let end = Instant::now() + LONG;
        while !done(&self.pty) {
            assert!(Instant::now() < end, "no {what}: {}", text(&self.pty));
            if self.pty.try_read() == 0 {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    }

    /// Read until `want` shows, the last thing printed before the program
    /// waits; nothing is under way then and the two cores must agree.
    fn read_to(&mut self, pane: &PaneHandle, want: &str) {
        self.until(want, |p| text(p).contains(want));
        let theirs = pane.look(|p| p.pty().core.snap_state()).unwrap();
        assert_eq!(self.pty.core.snap_state(), theirs, "level at {want:?}");
    }

    fn keys(&mut self, s: &str) {
        self.pty.writer().write_all(s.as_bytes()).unwrap();
    }
}

fn running(pid: u32) -> bool {
    // SAFETY: signal 0 only asks whether the process is there.
    unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
}

/// What the pane server is for: the app goes, the program does not, and the
/// next app shows it as it is by then.
#[test]
fn a_view_that_is_dropped_leaves_the_program_and_the_next_one_finds_it() {
    let p = host(
        "echo first:$$.; read a; echo got:$a.; sleep 1; echo alone.; read b; echo later:$b.; read c",
        1 << 20,
    );
    let mut a = view(&p);
    a.read_to(&p, "first:");
    let pid = a.pty.shell_pid().unwrap();
    assert!(text(&a.pty).contains(&format!("first:{pid}.")));
    std::thread::sleep(Duration::from_millis(80)); // past the read timeout
                                                   // Typed and left at once: what was typed still arrives.
    a.keys("one\n");
    // Not "still running": the drop would poll for its end, on the window's thread.
    assert!(a.pty.child.try_wait().is_err());
    drop(a.pty);
    wait_for("the server to see it leave", || a.served.is_finished());
    wait_for("the program to go on alone", || {
        p.look(|p| text(p.pty()).contains("alone.")).unwrap()
    });

    assert!(running(pid));
    let mut b = view(&p);
    b.read_to(&p, "alone.");
    assert!(text(&b.pty).contains("got:one."));
    assert_eq!(b.pty.shell_pid(), Some(pid));
    b.keys("two\n");
    b.read_to(&p, "later:two.");
    // The program says nothing now, so only the drop itself can end this.
    drop(b.pty);
    wait_for("a silent pane's server", || b.served.is_finished());
    p.close();
}

/// Two cores read the same question. Its answer is typed into the program,
/// so a second one lands in whatever it reads next.
#[test]
fn a_question_is_answered_once() {
    let p = host(
        "stty raw -echo; echo up.; dd bs=1 count=1 2>/dev/null; stty min 0 time 20; \
         printf '\\033[6n\\033]11;?\\007\\033[c'; n=$(wc -c); echo; echo bytes:$((n)).; exec sleep 9",
        1 << 20,
    );
    let mut v = view(&p);
    v.read_to(&p, "up.");
    v.keys("k");
    v.until("a count", |p| text(p).contains("bytes:"));
    let once = {
        let mut core = TermCore::new(SIZE);
        core.feed(b"up.\n\x1b[6n\x1b]11;?\x07\x1b[c");
        core.take_replies().unwrap().len()
    };
    let said = text(&v.pty);
    assert!(said.contains(&format!("bytes:{once}.")), "{once}: {said}");
    p.close();
}

#[test]
fn a_resize_reaches_the_program_and_lands_where_the_stream_says() {
    let p = host(
        "echo up.; read a; printf '%0100d\\n' 7; echo size:$(stty size | tr ' ' x).; read b",
        1 << 20,
    );
    let mut v = view(&p);
    v.read_to(&p, "up.");
    v.pty.resize(GridSize { cols: 41, rows: 9 });
    assert_eq!(v.pty.core.pty_size().cols, 60, "only asked for so far");
    // Refused by the server, which would hang up on it: never sent.
    v.pty.resize(GridSize {
        cols: 5000,
        rows: 9,
    });
    v.keys("\n");
    v.read_to(&p, "size:9x41.");
    assert_eq!(v.pty.core.pty_size().cols, 41);
    // Too narrow is as narrow as a terminal can be, as in a local pane.
    v.pty.resize(GridSize { cols: 1, rows: 9 });
    v.until("two columns", |p| p.core.pty_size().cols == 2);
    p.close();
}

#[path = "ptyremoteend_tests.rs"]
mod end;
#[path = "ptyremotelag_tests.rs"]
mod lag;
