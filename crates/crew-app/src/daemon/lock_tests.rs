use super::*;
use crate::ipc_types::{Reply, Request, PROTOCOL_V as V};
use std::path::PathBuf;
use std::time::Duration;

fn sock(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("crewl{}-{tag}.sock", std::process::id()))
}

#[test]
fn one_holder_at_a_time_and_the_next_when_it_is_gone() {
    let path = sock("one");
    let held = take(&path).unwrap();
    assert!(held.is_some());
    assert!(take(&path).unwrap().is_none());
    drop(held);
    // Not at once: a program another test is starting holds a copy of every
    // open file for the moment between its fork and its exec.
    let free = (0..2000).any(|_| {
        std::thread::sleep(Duration::from_millis(5));
        take(&path).unwrap().is_some()
    });
    assert!(free);
}

/// The gap the lock closes: another daemon has started and does not answer
/// yet, so asking the endpoint says that nobody is there.
#[test]
fn a_daemon_does_not_bind_over_one_that_is_still_starting() {
    let path = sock("gap");
    let _first = take(&path).unwrap().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let p = path.clone();
    std::thread::spawn(move || tx.send(crate::daemon::run_at(p)));
    let code = rx.recv_timeout(Duration::from_secs(20));
    assert_eq!(code, Ok(1), "it serves instead of refusing");
    assert!(!path.exists());
}

/// The daemon itself has the door, and holds the lock while it serves.
#[test]
fn a_running_daemon_hosts_terminals_and_holds_the_lock() {
    let path = sock("runs");
    let p = path.clone();
    std::thread::spawn(move || crate::daemon::run_at(p));
    let ask = || crate::ipc::exchange_at(&path, &Request::HostList { v: V });
    let first = (0..2000).find_map(|_| {
        std::thread::sleep(Duration::from_millis(5));
        ask()
    });
    assert_eq!(first, Some(Reply::Hosted { panes: Vec::new() }));
    assert!(take(&path).unwrap().is_none());
}
