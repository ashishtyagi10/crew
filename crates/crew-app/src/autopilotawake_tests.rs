#![cfg_attr(not(unix), allow(dead_code, unused_imports))]
use super::*;

#[cfg(unix)]
fn stand_in() -> Option<Child> {
    std::process::Command::new("/bin/sleep")
        .arg("30")
        .spawn()
        .ok()
}

#[cfg(unix)]
#[test]
fn held_while_wanted_and_the_process_ends_when_let_go() {
    let mut a = Awake::with(stand_in);
    a.hold(false);
    assert!(!a.held());
    a.hold(true);
    let pid = a.child.as_ref().map(Child::id).expect("held");
    a.hold(true);
    assert_eq!(
        a.child.as_ref().map(Child::id),
        Some(pid),
        "one hold, not one per tick"
    );
    a.hold(false);
    assert!(!a.held());
    let mut alive = std::process::Command::new("/bin/kill");
    alive.args(["-0", &pid.to_string()]);
    assert!(
        !alive.output().unwrap().status.success(),
        "the hold's process is gone"
    );
}

#[cfg(unix)]
#[test]
fn a_hold_killed_from_outside_is_taken_again() {
    let mut a = Awake::with(stand_in);
    a.hold(true);
    let c = a.child.as_mut().unwrap();
    let first = c.id();
    c.kill().unwrap();
    c.wait().unwrap();
    a.hold(true);
    assert!(a.held());
    assert_ne!(a.child.as_ref().map(Child::id), Some(first));
}

#[test]
fn the_test_suite_never_keeps_the_machine_awake() {
    let mut a = Awake::default();
    a.hold(true);
    assert!(!a.held());
}
