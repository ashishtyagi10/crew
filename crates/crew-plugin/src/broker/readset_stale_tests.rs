//! A read is a picture: a file changed after it is not replaced from it.
use serde_json::json;

use super::{call, dir, refusal, sys_surface, task, write, Session};

/// What another task, a formatter or the user wrote after this task's read
/// is not replaced from the stale read; reading again lets the write land.
#[test]
fn a_file_changed_since_the_read_is_not_replaced_from_it() {
    let d = dir();
    let a = d.join("a.rs");
    std::fs::write(&a, "fn a() {}\n").unwrap();
    let session = Session::default();
    let (one, two) = (task(&session), task(&session));
    let (stale, other) = (
        one.tools_with_sys(true).unwrap(),
        two.tools_with_sys(true).unwrap(),
    );
    call(&*stale, "read_file", json!({"path": a})).unwrap();
    call(&*other, "read_file", json!({"path": a})).unwrap();
    write(&*other, &a, "fn a() {}\nfn other() {}\n").unwrap();
    let e = write(&*stale, &a, "fn mine() {}\n").unwrap_err();
    assert!(e.contains("changed since this task read it"), "{e}");
    assert_eq!(
        std::fs::read_to_string(&a).unwrap(),
        "fn a() {}\nfn other() {}\n"
    );
    call(&*stale, "read_file", json!({"path": a})).unwrap();
    write(&*stale, &a, "fn mine() {}\n").unwrap();
    let _ = std::fs::remove_dir_all(&d);
}

/// The same size is no alibi: a moved modification time counts as a change.
#[test]
fn a_same_size_change_is_seen_by_its_time() {
    let d = dir();
    let a = d.join("a.rs");
    std::fs::write(&a, "aaaa\n").unwrap();
    let t = sys_surface();
    call(&*t, "read_file", json!({"path": a})).unwrap();
    std::fs::write(&a, "bbbb\n").unwrap();
    let past = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    let f = std::fs::File::options().write(true).open(&a).unwrap();
    f.set_modified(past).unwrap();
    assert!(write(&*t, &a, "cccc\n").is_err());
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "bbbb\n");
    let _ = std::fs::remove_dir_all(&d);
}

/// The task's own edit keeps its picture current, so a write after it lands,
/// unless the file had changed before the edit; an edit is never a read.
#[test]
fn the_tasks_own_edit_keeps_the_read_current() {
    let d = dir();
    let (a, b) = (d.join("a.rs"), d.join("b.rs"));
    std::fs::write(&a, "fn a() {}\n").unwrap();
    std::fs::write(&b, "fn b() {}\n").unwrap();
    let t = sys_surface();
    call(&*t, "read_file", json!({"path": a})).unwrap();
    call(
        &*t,
        "edit",
        json!({"path": a, "old": "fn a", "new": "fn longer_a"}),
    )
    .unwrap();
    write(&*t, &a, "fn whole() {}\n").unwrap();
    std::fs::write(&a, "fn whole() {}\nfn theirs() {}\n").unwrap();
    call(&*t, "edit", json!({"path": a, "old": "whole", "new": "w"})).unwrap();
    assert!(
        write(&*t, &a, "mine\n").is_err(),
        "the edit laundered a change"
    );
    call(
        &*t,
        "edit",
        json!({"path": b, "old": "fn b", "new": "fn c"}),
    )
    .unwrap();
    assert_eq!(write(&*t, &b, "blind\n").unwrap_err(), refusal(&b));
    let _ = std::fs::remove_dir_all(&d);
}
