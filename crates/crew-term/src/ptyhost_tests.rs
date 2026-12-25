//! Real programs on real ptys, with clients that come, go and stall.
use super::*;
use crate::HeadlessTerm;
use std::io::Write;
use std::time::{Duration, Instant};

const SIZE: GridSize = GridSize { cols: 60, rows: 12 };

/// A client: a core of its own, fed only what `take` hands it.
struct Mirror {
    id: ClientId,
    core: HeadlessTerm,
    snaps: usize,
    exits: usize,
}

impl Mirror {
    fn attach(p: &mut HostedPane) -> Self {
        Self {
            id: p.attach(),
            core: HeadlessTerm::new(SIZE),
            snaps: 0,
            exits: 0,
        }
    }

    fn sync(&mut self, p: &mut HostedPane) {
        for ev in p.take(self.id).expect("attached") {
            match ev {
                PaneEvent::Snapshot { size, snap } => {
                    self.core = HeadlessTerm::new(size);
                    self.core.feed(&snap.bytes);
                    self.snaps += 1;
                }
                PaneEvent::Output(b) => self.core.feed(&b),
                PaneEvent::Resized(size) => self.core.resize(size),
                PaneEvent::Exited => self.exits += 1,
            }
        }
    }

    /// Level with the pane: every cell, mode, cursor and scrollback row.
    fn assert_level(&mut self, p: &mut HostedPane, when: &str) {
        self.sync(p);
        assert_eq!(self.core.snap_state(), p.pty.core.snap_state(), "{when}");
    }
}

fn host(script: &str) -> HostedPane {
    let args = ["-c".to_string(), script.to_string()];
    HostedPane::new(PtyTerm::spawn_args(SIZE, "/bin/sh", &args).unwrap(), SIZE)
}

fn screen(p: &HostedPane) -> String {
    let mut cs = p.pty.cells(false);
    cs.sort_by_key(|c| (c.row, c.col));
    cs.iter().map(|c| c.c).collect()
}

/// Pump until `done`, running `each` after every pump.
fn pump_until(
    p: &mut HostedPane,
    mut each: impl FnMut(&mut HostedPane),
    done: impl Fn(&HostedPane) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done(p) {
        assert!(Instant::now() < end, "timed out; screen: {}", screen(p));
        if p.pump() == 0 {
            std::thread::sleep(Duration::from_millis(2));
        }
        each(p);
    }
}

fn shows(text: &'static str) -> impl Fn(&HostedPane) -> bool {
    move |p| screen(p).contains(text)
}

fn send(p: &HostedPane, line: &str) {
    p.pty().writer().write_all(line.as_bytes()).unwrap();
}

/// The plan's exit test for step 3, without its socket: one client leaves,
/// the program goes on alone, and the next client finds the same process
/// and the same screen, then keeps level with it.
#[test]
fn a_new_client_finds_the_same_program_and_the_same_screen() {
    let mut p = host(
        "echo first $$; read a; i=0; while [ $i -lt 40 ]; do \
         printf '\\033[3%dmline %d\\033[0m\\n' $((i%8)) $i; i=$((i+1)); done; \
         echo alone:$$; read b; echo later:$$; read c",
    );
    let pid = p.pty().shell_pid().expect("a pid");
    let mut a = Mirror::attach(&mut p);
    pump_until(&mut p, |_| {}, shows("first"));
    a.assert_level(&mut p, "the first client");
    p.detach(a.id);
    assert_eq!(p.take(a.id), None, "a client that left is sent nothing");

    send(&p, "\n");
    pump_until(&mut p, |_| {}, shows("alone"));
    let mut b = Mirror::attach(&mut p);
    b.assert_level(&mut p, "attached to a program that ran alone");
    assert!(b.core.history_lines() > 20, "scrollback came along");
    assert!(screen(&p).contains(&format!("alone:{pid}")));

    send(&p, "\n");
    pump_until(&mut p, |_| {}, shows("later"));
    b.assert_level(&mut p, "live output after the snapshot");
    assert_eq!(b.snaps, 1, "live output is not another snapshot");
    assert!(screen(&p).contains(&format!("later:{pid}")));
}

/// The program stopped in the middle of an escape, across two reads.
#[test]
fn a_client_that_attaches_inside_an_escape_gets_the_rest_of_it() {
    let mut p = host("printf 'go\\033[3'; read a; printf '8;5;1'; read b; printf '96mRED'; read c");
    pump_until(&mut p, |_| {}, shows("go"));
    send(&p, "\n");
    // The echoed newline is swallowed into the open sequence, so wait on
    // the bytes, not the screen.
    pump_until(&mut p, |_| {}, |p| p.pty.tail_len() >= 8);
    let mut m = Mirror::attach(&mut p);
    m.sync(&mut p);
    send(&p, "\n");
    pump_until(&mut p, |_| {}, shows("RED"));
    m.assert_level(&mut p, "after the escape closed");
    assert!(!screen(&p).contains("96m"), "{}", screen(&p));
}

/// Lines wrap at the size they were printed at, so the resize has to reach
/// the client between the same two bytes.
#[test]
fn a_resize_lands_at_its_place_in_the_stream() {
    let long = "w".repeat(150);
    let mut p = host(&format!(
        "stty -echo; echo {long}; echo one; read a; echo {long}; echo two; read b"
    ));
    let mut m = Mirror::attach(&mut p);
    m.sync(&mut p);
    pump_until(&mut p, |_| {}, shows("one"));
    p.resize(GridSize { cols: 41, rows: 9 });
    send(&p, "\n");
    pump_until(&mut p, |_| {}, shows("two"));
    p.resize(GridSize { cols: 77, rows: 20 });
    p.resize(GridSize { cols: 77, rows: 20 });
    // Not drained until now: output, resize, output, resize in one take.
    let n = p.clients[0]
        .queue
        .iter()
        .filter(|e| matches!(e, PaneEvent::Resized(_)));
    assert_eq!(n.count(), 2, "the same size twice is one resize");
    m.assert_level(&mut p, "two resizes in one take");
    assert_eq!(m.snaps, 1);
    let mut late = Mirror::attach(&mut p);
    late.assert_level(&mut p, "a snapshot at the new size");
}

/// Each client hears of the exit once, after the last output, even one that
/// attaches to a program that is already gone.
#[test]
fn the_exit_is_told_once_after_the_last_output() {
    let mut p = host("echo last words");
    let mut a = Mirror::attach(&mut p);
    a.sync(&mut p);
    pump_until(&mut p, |_| {}, |p| p.pty().exited());
    let evs = p.take(a.id).unwrap();
    assert!(matches!(evs.first(), Some(PaneEvent::Output(_))), "{evs:?}");
    assert_eq!(evs.last(), Some(&PaneEvent::Exited));
    assert_eq!(p.take(a.id), Some(vec![]));
    let mut late = Mirror::attach(&mut p);
    late.assert_level(&mut p, "attached to a pane that ended");
    late.sync(&mut p);
    assert_eq!((late.snaps, late.exits), (1, 1));
}

/// What a client that does not read costs.
#[path = "ptyhoststall_tests.rs"]
mod stall;
