//! Resume: a note filed in one broker run is back after the next run's start
//! and a `/resume`, and a fork reads its parent's without writing.
use std::sync::Arc;

use super::*;

fn tmp(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("crew-decide-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// A note that saves under `base`, as the live broker's does.
fn saving(base: &Path) -> Arc<Decisions> {
    Decisions::at(base, false)
}

#[test]
fn a_resumed_session_gets_the_previous_runs_decisions_back() {
    let base = tmp("resume");
    let first = saving(&base);
    first.add("use parking_lot, not std Mutex").unwrap();
    first.add("don't touch the migrations").unwrap();
    first.retire(2).unwrap();
    first.add("the API returns cents").unwrap();
    // The broker restarts: the live note rotates to the resumable one.
    rotate(&base, true);
    assert!(load_live(&base).is_empty());
    let second = saving(&base);
    assert_eq!(second.block(), "");
    restore_last(&second, &base);
    assert_eq!(
        second.items(),
        ["use parking_lot, not std Mutex", "the API returns cents"]
    );
    // And it is saved again, so a second restart still has it.
    assert_eq!(load_live(&base).len(), 2);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_run_that_filed_nothing_leaves_no_stale_note_beside_its_conversation() {
    let base = tmp("keep");
    saving(&base).add("old run").unwrap();
    rotate(&base, true);
    // The next run filed nothing, but its conversation rotates: the old note goes.
    rotate(&base, true);
    let d = Decisions::default();
    restore_last(&d, &base);
    assert!(d.items().is_empty(), "{:?}", d.items());
    // A start with no session log to rotate leaves both files as they were.
    saving(&base).add("kept").unwrap();
    rotate(&base, true);
    rotate(&base, false);
    restore_last(&d, &base);
    assert_eq!(d.items(), ["kept"]);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_file_edited_by_hand_is_cleaned_and_capped_on_the_way_in() {
    let base = tmp("hand");
    std::fs::create_dir_all(base.join(".crew")).unwrap();
    let many: Vec<String> = (0..20).map(|n| format!("r{n}\u{7}")).collect();
    std::fs::write(
        base.join(".crew").join("decisions-last.md"),
        many.join("\n"),
    )
    .unwrap();
    let d = Decisions::default();
    restore_last(&d, &base);
    assert_eq!(d.items().len(), crate::broker::decide::MAX);
    assert_eq!(d.items().last().unwrap(), "r19");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_fork_starts_from_the_parents_live_note_and_never_writes_it() {
    let base = tmp("fork");
    saving(&base).add("inherited").unwrap();
    let fork = Decisions::at(&base, true);
    assert_eq!(fork.items(), ["inherited"]);
    fork.add("the fork's own").unwrap();
    assert_eq!(
        load_live(&base),
        ["inherited"],
        "the parent's file is its own"
    );
    let _ = std::fs::remove_dir_all(&base);
}

/// The wiring: `/resume` itself (the intent router's "pick up where we left
/// off") hands the previous run's note to the session.
#[test]
fn the_resume_command_restores_the_note_into_the_session() {
    let base = tmp("cmd");
    saving(&base).add("use parking_lot, not std Mutex").unwrap();
    rotate(&base, true);
    std::fs::write(base.join(".crew").join("last-session.md"), "user: hi\n").unwrap();
    let session = crate::broker::session::Session::new();
    let mut said = Vec::new();
    crate::broker::sessionlog::resume_at(&session, &base, &mut |ev| {
        said.push(ev);
        Ok(())
    })
    .unwrap();
    assert_eq!(
        session.decisions.items(),
        ["use parking_lot, not std Mutex"]
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_live_note_rotates_even_when_the_session_log_did_not() {
    let base = tmp("always");
    saving(&base).add("pinned").unwrap();
    rotate(&base, false);
    assert!(load_live(&base).is_empty(), "the live file moved");
    let d = Decisions::default();
    restore_last(&d, &base);
    assert_eq!(d.items(), ["pinned"]);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn saving_replaces_the_file_whole_and_leaves_no_temp_behind() {
    let base = tmp("atomic");
    saving(&base).add("one").unwrap();
    let dir = base.join(".crew");
    // A second name for the live file: a write in place would change it too.
    #[cfg(unix)]
    {
        std::fs::hard_link(live(&base), dir.join("alias")).unwrap();
        saving(&base).add("two").unwrap();
        assert_eq!(std::fs::read_to_string(dir.join("alias")).unwrap(), "one");
    }
    assert_eq!(load_live(&base).last().map(String::as_str), Some("two"));
    let names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".tmp"))
        .collect();
    assert!(names.is_empty(), "{names:?}");
    let _ = std::fs::remove_dir_all(&base);
}
