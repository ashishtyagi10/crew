use super::owner_of;
use crate::ptyowner::fake::{Table, ME, ROOT};

#[test]
fn a_child_of_the_pane_is_an_owner_with_its_start_and_launch() {
    let mut t = Table::under_root([]);
    t.put(2000, Some(ROOT), ME, 7);
    let o = owner_of(&mut t, 2000, ROOT).expect("vetted");
    assert_eq!((o.pid, o.start), (2000, 7));
    assert_eq!(o.launch.argv, vec!["prog-2000-7".to_string()]);
    assert!(!o.launch.first);
}

#[test]
fn another_users_or_an_outside_process_is_not() {
    let mut t = Table::under_root([]);
    t.put(2000, Some(ROOT), ME + 1, 7);
    t.put(3000, None, ME, 7);
    assert_eq!(owner_of(&mut t, 2000, ROOT), None);
    assert_eq!(owner_of(&mut t, 3000, ROOT), None);
    assert_eq!(owner_of(&mut t, 4000, ROOT), None);
}
