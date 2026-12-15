use super::fake::{Table, ME, ROOT};
use super::*;

#[test]
fn the_first_process_itself_may_own_a_record() {
    // `crew pane run --shell none -- claude`: the program IS the root.
    let mut t = Table::under_root([]);
    assert_eq!(vet(&mut t, ROOT, ROOT), Some(1));
}

#[test]
fn a_grandchild_may_and_a_stranger_may_not() {
    let mut t = Table::under_root([7]);
    t.put(8, Some(7), ME, 5);
    assert_eq!(vet(&mut t, 8, ROOT), Some(5), "its own start time");
    // Another tty's tree: same user, parent chain never meets ROOT.
    t.put(2000, None, ME, 1);
    t.put(2001, Some(2000), ME, 1);
    assert_eq!(vet(&mut t, 2001, ROOT), None);
}

#[test]
fn another_user_or_a_dead_pid_may_not() {
    let mut t = Table::under_root([7]);
    t.put(9, Some(ROOT), ME + 1, 1);
    assert_eq!(vet(&mut t, 9, ROOT), None, "another user");
    assert_eq!(vet(&mut t, 42, ROOT), None, "no such process");
}

#[test]
fn a_parent_loop_ends() {
    let mut t = Table::under_root([]);
    t.put(7, Some(8), ME, 1);
    t.put(8, Some(7), ME, 1);
    assert_eq!(vet(&mut t, 7, ROOT), None);
}

#[test]
fn a_reused_pid_is_not_alive() {
    let mut t = Table::under_root([7]);
    assert!(alive(&mut t, 7, 1));
    t.put(7, Some(ROOT), ME, 9);
    assert!(!alive(&mut t, 7, 1), "same pid, new process");
}

/// The real table: this test process is its parent's descendant, its
/// parent is not its descendant, and it runs as us.
#[cfg(unix)]
#[test]
fn the_os_table_knows_this_process() {
    let mut os = OsProcs;
    let me = std::process::id();
    // SAFETY: getppid has no preconditions.
    let parent = unsafe { libc::getppid() } as u32;
    let p = os.get(me).expect("this process");
    assert_eq!(p.parent, Some(parent));
    assert_eq!(p.uid, os.me());
    assert!(
        p.start > 0,
        "no start time: a reused pid would pass as alive"
    );
    assert!(vet(&mut os, me, parent).is_some());
    assert!(vet(&mut os, parent, me).is_none());
    assert!(alive(&mut os, me, p.start));
}
