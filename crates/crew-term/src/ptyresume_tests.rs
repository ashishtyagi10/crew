use super::*;
use crate::osc7577::mac;
use std::time::Instant;

use crate::ptyowner::fake::{Table, ME, ROOT};

const TOKEN: &str = "dummy-token-replace-me";
const NOW: u64 = 1795543200;

fn report(pid: u32, time: u64, tail: &str) -> Vec<u8> {
    let body = format!("pid={pid}:time={time}:{tail}");
    format!("{body}:mac={}", mac(body.as_bytes(), TOKEN)).into_bytes()
}

/// Owners 1..=40 and 7, each a child of the pane's first process.
fn table() -> Table {
    Table::under_root(1..=40)
}

fn feed_in(set: &mut ResumeSet, t: &mut Table, body: &[u8]) {
    let v = check(body, TOKEN, NOW, |p| set.last(p), false);
    set.apply(v, t, ROOT);
}

fn feed(set: &mut ResumeSet, body: &[u8]) {
    feed_in(set, &mut table(), body);
}

/// One fixture that starts with a record, so both outcomes can fail.
fn holding() -> ResumeSet {
    let mut set = ResumeSet::default();
    feed(&mut set, &report(7, NOW, "argv=bnZpbQ"));
    assert_eq!(set.records().len(), 1);
    set
}

#[test]
fn a_bad_mac_leaves_the_record_but_a_signed_reject_removes_it() {
    let mut set = holding();
    let mut forged = report(7, NOW, "argv=bnZpbQ:argv=bnZpbQ");
    *forged.last_mut().unwrap() ^= 1;
    feed(&mut set, &forged);
    assert_eq!(set.records().len(), 1, "an unsigned report changed nothing");
    feed(&mut set, &report(7, NOW, "argv=bnZpbQ:argv=bnZpbQ"));
    assert!(
        set.records().is_empty(),
        "a signed repeated key removes the owner's record"
    );
}

#[test]
fn a_clear_still_guards_against_replaying_an_older_report() {
    let mut set = holding();
    feed(&mut set, &report(7, NOW + 2, "clear=1"));
    assert!(set.records().is_empty());
    feed(&mut set, &report(7, NOW + 1, "argv=bnZpbQ"));
    assert!(
        set.records().is_empty(),
        "an older report came back after clear"
    );
}

#[test]
fn a_seventeenth_owner_does_not_push_one_out() {
    let mut set = ResumeSet::default();
    for pid in 1..=17 {
        feed(&mut set, &report(pid, NOW, "argv=bnZpbQ"));
    }
    assert_eq!(set.records().len(), 16);
    assert!(set.records().iter().all(|r| r.pid != 17));
}

#[test]
fn dead_owners_make_room_before_the_cap() {
    let (mut set, mut t) = (ResumeSet::default(), table());
    for pid in 1..=16 {
        feed_in(&mut set, &mut t, &report(pid, NOW, "argv=bnZpbQ"));
    }
    for pid in 1..=16 {
        t.kill(pid);
    }
    feed_in(&mut set, &mut t, &report(17, NOW, "argv=bnZpbQ"));
    let pids: Vec<u32> = set.records().iter().map(|r| r.pid).collect();
    assert_eq!(pids, [17], "the dead were pruned and the 17th stored");
}

#[test]
fn an_owner_outside_the_pane_is_ignored_not_rejected() {
    let (mut set, mut t) = (holding(), table());
    t.put(2000, None, ME, 1); // another tty's program, same user
    t.put(41, Some(ROOT), ME + 1, 1); // inside, but another user
    for pid in [2000, 41, 99] {
        feed_in(&mut set, &mut t, &report(pid, NOW, "argv=bnZpbQ"));
        assert_eq!(set.last(pid), None, "pid {pid}: its time was stamped");
    }
    let pids: Vec<u32> = set.records().iter().map(|r| r.pid).collect();
    assert_eq!(pids, [7], "only the vetted owner holds a record");
}

#[test]
fn an_owner_moved_under_pid_1_keeps_updating_its_record() {
    let (mut set, mut t) = (ResumeSet::default(), table());
    feed_in(&mut set, &mut t, &report(7, NOW, "argv=bnZpbQ"));
    t.put(7, None, ME, 1); // its parent exited: same process, no path to ROOT
    feed_in(&mut set, &mut t, &report(7, NOW + 1, "argv=bnZpbQ,LXY"));
    assert_eq!(set.records()[0].argv, ["nvim", "-v"]);
}

#[test]
fn a_reused_pid_cannot_take_over_the_dead_owners_record() {
    let (mut set, mut t) = (ResumeSet::default(), table());
    feed_in(&mut set, &mut t, &report(7, NOW, "argv=bnZpbQ"));
    t.put(7, None, ME, 9); // pid 7 is now someone else, outside the pane
    feed_in(&mut set, &mut t, &report(7, NOW + 1, "argv=bnZpbQ,LXY"));
    assert_eq!(set.records()[0].argv, ["nvim"], "the stranger changed it");
}

#[test]
fn a_record_lingers_two_seconds_after_its_owner_exits() {
    let (mut set, mut t) = (ResumeSet::default(), table());
    feed_in(&mut set, &mut t, &report(7, NOW, "argv=bnZpbQ"));
    feed_in(&mut set, &mut t, &report(8, NOW, "argv=bnZpbQ"));
    let t0 = Instant::now();
    set.sweep(&mut t, t0);
    assert!(!set.exited(7), "a live owner is not gone");
    t.kill(7);
    t.put(8, Some(ROOT), ME, 9); // pid 8 reused: its owner is gone too
    set.sweep(&mut t, t0 + LINGER / 4);
    assert!(set.exited(7) && set.exited(8));
    set.sweep(&mut t, t0 + LINGER);
    assert_eq!(set.records().len(), 2, "still within the linger");
    set.sweep(&mut t, t0 + LINGER / 4 + LINGER);
    assert!(set.records().is_empty());
}

/// The longest sequence the spec says no terminal may refuse, 2048 bytes
/// counting `ESC ] 7577 ;` and `ESC \`, gets through the sniffer whole.
#[test]
fn a_2048_byte_sequence_is_accepted() {
    let pad = |n: usize| report(7, NOW, &format!("argv=bnZpbQ:x={}", "a".repeat(n)));
    let n = 2048 - 7 - 2 - pad(0).len();
    let body = pad(n);
    let mut seq = b"\x1b]7577;".to_vec();
    seq.extend(&body);
    seq.extend(b"\x1b\\");
    assert_eq!(seq.len(), 2048);
    let mut osc = crate::osc::OscScanner::default();
    osc.feed(&seq);
    let mut set = ResumeSet::default();
    for b in osc.take_resume() {
        feed(&mut set, &b);
    }
    assert_eq!(set.records().len(), 1);
}

/// End to end: a shell signs with the token it was handed, the pane holds
/// the record, and a RIS after it does not clear it.
#[cfg(unix)]
#[test]
fn a_shell_signed_report_lands_and_survives_ris() {
    use crate::model::GridSize;
    use std::io::Write;
    use std::time::Duration;
    let mut term = PtyTerm::spawn(GridSize { cols: 80, rows: 10 }, "sh").unwrap();
    let script = r#"B="pid=$$:time=$(date +%s):argv=$(printf sleep | base64)"; M=$(printf '%s:%s' "$B" "$OSC7577_TOKEN" | shasum -a 256 | cut -c1-64); printf '\033]7577;%s:mac=%s\033\\\033c' "$B" "$M""#;
    let mut w = term.writer();
    w.write_all(format!("{script}\n").as_bytes()).unwrap();
    w.flush().unwrap();
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end && term.resume_records().is_empty() {
        term.try_read();
        std::thread::sleep(Duration::from_millis(20));
    }
    let recs = term.resume_records();
    assert_eq!(recs.len(), 1, "no record landed");
    assert_eq!(recs[0].argv, ["sleep"]);
    assert_eq!(Some(recs[0].pid), term.child.process_id());
}

/// A signed reject stamps its time, so the report it replaced cannot be
/// replayed back inside the window.
#[test]
fn a_reject_still_guards_against_replaying_an_older_report() {
    let mut set = holding();
    feed(&mut set, &report(7, NOW + 5, "argv=bnZpbQ:argv=bnZpbQ"));
    assert!(set.records().is_empty());
    feed(&mut set, &report(7, NOW, "argv=bnZpbQ"));
    assert!(set.records().is_empty(), "the replaced report came back");
}

/// A burst over the sniffer's queue keeps the newest: the last word wins.
#[test]
fn a_burst_keeps_the_final_clear() {
    let mut seq = Vec::new();
    let mut push = |b: Vec<u8>| {
        seq.extend(b"\x1b]7577;");
        seq.extend(b);
        seq.push(0x07);
    };
    for pid in 1..=16 {
        push(report(pid, NOW, "argv=bnZpbQ"));
    }
    push(report(16, NOW, "clear=1"));
    let mut osc = crate::osc::OscScanner::default();
    osc.feed(&seq);
    let mut set = ResumeSet::default();
    for b in osc.take_resume() {
        feed(&mut set, &b);
    }
    assert!(
        set.records().iter().all(|r| r.pid != 16),
        "the final clear was dropped"
    );
}

/// The owner is the pane's first process (`crew pane run --shell none`):
/// when it exits it stays crew's unreaped zombie, and must still count as
/// gone, or its record would outlive it for good.
#[cfg(unix)]
#[test]
fn a_first_process_that_exits_unreaped_is_gone() {
    use crate::model::GridSize;
    use std::time::Duration;
    let script = r#"B="pid=$$:time=$(date +%s):argv=$(printf sleep | base64)"; M=$(printf '%s:%s' "$B" "$OSC7577_TOKEN" | shasum -a 256 | cut -c1-64); printf '\033]7577;%s:mac=%s\033\\' "$B" "$M"; sleep 1"#;
    let args = ["-c".to_string(), script.to_string()];
    let size = GridSize { cols: 80, rows: 10 };
    let mut term = PtyTerm::spawn_in(size, "/bin/sh", &args, None).unwrap();
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end && term.resume_records().is_empty() {
        term.try_read();
        std::thread::sleep(Duration::from_millis(20));
    }
    let pid = term.resume_records()[0].pid;
    // No more try_read: nothing may reap it.
    while Instant::now() < end && !term.resume_exited(pid) {
        term.sweep_resume();
        std::thread::sleep(Duration::from_millis(50));
    }
    let stat = std::process::Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .unwrap();
    let stat = String::from_utf8_lossy(&stat.stdout);
    assert!(stat.trim_start().starts_with('Z'), "not a zombie: {stat:?}");
    assert!(
        term.resume_exited(pid),
        "a zombie owner still counted as alive"
    );
    std::thread::sleep(LINGER + Duration::from_millis(100));
    term.sweep_resume();
    assert!(term.resume_records().is_empty());
}

#[test]
fn the_launch_is_read_once_and_outlives_its_owner_but_not_a_reused_pid() {
    let mut set = ResumeSet::default();
    let mut t = table();
    feed_in(&mut set, &mut t, &report(7, NOW, "argv=bnZpbQ"));
    let argv = |set: &ResumeSet| set.launch(7).map(|l| l.argv.clone());
    assert_eq!(argv(&set), Some(vec!["prog-7-1".to_string()]));
    t.kill(7);
    set.sweep(&mut t, Instant::now());
    assert!(set.exited(7));
    assert_eq!(
        argv(&set),
        Some(vec!["prog-7-1".to_string()]),
        "a lingering record lost how its owner was started"
    );
    t.put(7, Some(ROOT), ME, 2);
    feed_in(&mut set, &mut t, &report(7, NOW + 1, "argv=bnZpbQ"));
    assert_eq!(
        argv(&set),
        Some(vec!["prog-7-2".to_string()]),
        "a new process on a reused pid kept the old one's command line"
    );
}
