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

fn edit(t: &dyn crew_hive::tools::Tools, a: &std::path::Path, old: &str) -> Result<String, String> {
    call(
        t,
        "edit",
        json!({"path": a, "old": old, "new": format!("{old}_x")}),
    )
}

const NOTE: &str = "changed since this task read it (a command, a hook";

/// The first edit to meet a change it never saw says so, hit or miss; the
/// next one is quiet; a re-read re-arms it; the task's own edits never do.
#[test]
fn an_edit_on_a_file_changed_since_the_read_says_so_once() {
    let d = dir();
    let a = d.join("a.rs");
    std::fs::write(&a, "fn a() {}\n").unwrap();
    let t = sys_surface();
    call(&*t, "read_file", json!({"path": a})).unwrap();
    let own = edit(&*t, &a, "fn a").unwrap();
    assert!(!own.contains(NOTE), "{own}");
    assert!(!edit(&*t, &a, "_x").unwrap().contains(NOTE));
    std::fs::write(&a, "fn theirs() {}\n").unwrap();
    let miss = edit(&*t, &a, "fn gone").unwrap_err();
    assert!(miss.contains(NOTE), "{miss}");
    assert!(miss.contains("is not in the file"), "{miss}");
    assert!(
        write(&*t, &a, "mine\n").is_err(),
        "a noted miss let a write in"
    );
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "fn theirs() {}\n");
    std::fs::write(&a, "fn theirs() {}\nfn more() {}\n").unwrap();
    let quiet = edit(&*t, &a, "more").unwrap();
    assert!(!quiet.contains(NOTE), "{quiet}");
    call(&*t, "read_file", json!({"path": a})).unwrap();
    std::fs::write(&a, "fn later() {}\n").unwrap();
    let hit = edit(&*t, &a, "later").unwrap();
    assert!(hit.contains(NOTE), "{hit}");
    let _ = std::fs::remove_dir_all(&d);
}

/// A file this task never read gets no note: there is no picture to be stale.
#[test]
fn an_edit_on_a_file_never_read_says_nothing_of_change() {
    let d = dir();
    let a = d.join("a.rs");
    std::fs::write(&a, "fn a() {}\n").unwrap();
    let t = sys_surface();
    std::fs::write(&a, "fn b() {}\n").unwrap();
    let out = edit(&*t, &a, "fn b").unwrap();
    assert!(!out.contains(NOTE), "{out}");
    let _ = std::fs::remove_dir_all(&d);
}
