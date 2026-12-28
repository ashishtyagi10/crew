//! Real programs, asked for through the handle only.
use super::*;
use crate::PtyTerm;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Instant;

const SIZE: GridSize = GridSize { cols: 60, rows: 12 };
const LONG: Duration = Duration::from_secs(20);

pub(crate) fn host(script: &str, cap: usize) -> PaneHandle {
    let args = ["-c".to_string(), script.to_string()];
    let pty = PtyTerm::spawn_args(SIZE, "/bin/sh", &args).unwrap();
    PaneHandle::spawn(HostedPane::new(pty, SIZE).capped(cap)).unwrap()
}

/// `next`, on a thread so a pane that never answers fails the test instead
/// of hanging it.
fn next(p: &PaneHandle, id: ClientId) -> Receiver<Option<Vec<PaneEvent>>> {
    let ((tx, rx), p) = (channel(), p.clone());
    std::thread::spawn(move || tx.send(p.next(id)));
    rx
}

fn text(evs: &[PaneEvent]) -> String {
    let bytes = |e: &PaneEvent| match e {
        PaneEvent::Output(b) => b.to_vec(),
        PaneEvent::Snapshot { snap, .. } => snap.bytes.clone(),
        _ => Vec::new(),
    };
    String::from_utf8_lossy(&evs.iter().flat_map(bytes).collect::<Vec<_>>()).into()
}

/// Read until `want` has been printed; every batch must bring something.
fn read_to(p: &PaneHandle, id: ClientId, want: &str) -> Vec<PaneEvent> {
    let mut all = Vec::new();
    while !text(&all).contains(want) {
        let got = next(p, id).recv_timeout(LONG);
        let evs = got.unwrap_or_else(|_| panic!("no {want:?} in {:?}", text(&all)));
        let evs = evs.expect("still attached");
        assert!(!evs.is_empty(), "woken for nothing");
        all.extend(evs);
    }
    all
}

/// Past `SETTLE` the thread waits on nothing but its bell, so an echo that
/// comes back was rung for.
#[test]
fn an_idle_pane_wakes_for_its_program() {
    let p = host("echo ready; read a; echo woke; read b", 1 << 20);
    let mut c = p.attach(|| {}).unwrap();
    read_to(&p, c.id, "ready");
    let waiting = next(&p, c.id);
    let quiet = waiting.recv_timeout(SETTLE * 3);
    assert_eq!(quiet, Err(RecvTimeoutError::Timeout), "nothing to say yet");
    c.input.write_all(b"\n").unwrap();
    let mut said = text(&waiting.recv_timeout(LONG).expect("woken").unwrap());
    if !said.contains("woke") {
        said += &text(&read_to(&p, c.id, "woke"));
    }
    assert!(said.contains("woke"), "{said:?}");
    p.close();
}

/// `next` comes back empty-handed for a client that left and for every
/// client of a closed pane, and closing ends the program.
#[test]
fn leaving_ends_one_wait_and_closing_ends_them_all() {
    let p = host("echo up; read a", 1 << 20);
    let (a, b) = (p.attach(|| {}).unwrap(), p.attach(|| {}).unwrap());
    read_to(&p, a.id, "up");
    read_to(&p, b.id, "up");
    let (wa, wb) = (next(&p, a.id), next(&p, b.id));
    p.detach(a.id);
    assert_eq!(wa.recv_timeout(LONG), Ok(None), "the client that left");
    assert_eq!(p.next(a.id), None, "and asks again");
    assert_eq!(wb.recv_timeout(SETTLE), Err(RecvTimeoutError::Timeout));

    let pid = p.look(|p| p.pty().shell_pid()).flatten().unwrap() as libc::pid_t;
    // SAFETY: signal 0 only asks whether the process is there.
    let alive = || unsafe { libc::kill(pid, 0) } == 0;
    assert!(alive());
    p.close();
    assert_eq!(wb.recv_timeout(LONG), Ok(None), "the pane closed");
    let end = Instant::now() + LONG;
    while alive() {
        assert!(Instant::now() < end, "the program outlived its pane");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(p.attach(|| {}).is_none());
}

/// A program that ends is not a pane that closed: its last screen is still
/// there for whoever comes next. It ends quietly, long after its last
/// output, so only the end itself can be what wakes the first client.
#[test]
fn a_program_that_ended_still_has_a_screen_to_show() {
    let p = host("echo last words; sleep 0.6", 1 << 20);
    for who in ["there at the end", "too late"] {
        let c = p.attach(|| {}).unwrap();
        let mut evs = read_to(&p, c.id, "last words");
        while evs.last() != Some(&PaneEvent::Exited) {
            evs.extend(next(&p, c.id).recv_timeout(LONG).expect(who).unwrap());
        }
        let exits = evs.iter().filter(|e| **e == PaneEvent::Exited).count();
        assert_eq!(exits, 1, "{who}");
    }
    p.close();
}

/// The question sits inside a synchronized update the program never ends.
/// Nothing rings when that update's time is up, and the program is waiting;
/// a client that asks for something meanwhile does not put it off.
#[test]
fn a_question_inside_an_update_left_open_is_answered() {
    let ask = "stty raw -echo; echo up; dd bs=1 count=1 2>/dev/null; \
               printf '\\033[?2026h\\033[6n'; dd bs=1 count=3 2>/dev/null; echo heard; read a";
    let p = host(ask, 1 << 20);
    let mut c = p.attach(|| {}).unwrap();
    read_to(&p, c.id, "up");
    c.input.write_all(b"k").unwrap();
    read_to(&p, c.id, "\x1b[6n");
    p.look(|_| {}).unwrap();
    read_to(&p, c.id, "heard");
    p.close();
}
