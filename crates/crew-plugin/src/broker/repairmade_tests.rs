use super::super::selfcheck::outcome;
use super::super::selfrepair::{take_one_pass, Failure};
use super::super::session::Session;
use super::*;

use std::path::PathBuf;
use std::sync::atomic::Ordering;

/// A repo a task has just edited (`lib.rs`, from the checkpoint in `Session::last_tree`), whose
/// check has failed.
struct Broken {
    dir: PathBuf,
    session: Session,
}

impl Drop for Broken {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn broken(tag: &str) -> Broken {
    let dir = std::env::temp_dir().join(format!("crew-repairmade-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    super::super::checkpoint::git(&dir, &["init", "-q"], None).unwrap();
    std::fs::write(dir.join("lib.rs"), "one\ntwo\n").unwrap();
    let session = Session::default();
    *session.last_tree.lock().unwrap() = tree(Some(&dir));
    std::fs::write(dir.join("lib.rs"), "one\nTASK\n").unwrap();
    Broken { dir, session }
}

impl Broken {
    /// Take the pass with `check` as the check after it; what smith said, in order.
    fn pass(&self, check: &str, pass: impl Fn(&Path) -> anyhow::Result<()>) -> Vec<String> {
        let mut said = Vec::new();
        let mut emit = |ev: PluginEvent| {
            if let PluginEvent::Message { text, .. } = ev {
                said.push(text);
            }
            Ok(())
        };
        let o = outcome(Ok("exit 1\nerror: broken\n".into()));
        let f = Failure {
            task: 7,
            cmd: check,
            o: &o,
            seen: None,
            passed_before: false,
            dir: Some(&self.dir),
        };
        let _ = take_one_pass(&self.session, &f, &mut |_| pass(&self.dir), &mut emit);
        said
    }

    fn passed_last(&self, check: &str) -> bool {
        super::super::recall::lock(&self.session.recall).passed_last(check)
    }
}

fn fix(dir: &Path) -> anyhow::Result<()> {
    std::fs::write(dir.join("fixture.txt"), "new\n")?;
    Ok(())
}

#[test]
fn the_pass_names_its_own_edit_with_its_diff_and_not_the_tasks() {
    let said = broken("own").pass("true", fix);
    let head = "task #7 repair pass \u{b7} 1 file changed (+1 \u{2212}0): + fixture.txt\n```diff\n";
    assert!(said[1].starts_with(head), "{said:?}");
    assert!(said[1].contains("+new"), "{said:?}");
    assert!(!said[1].contains("TASK"), "the task's edit again: {said:?}");
    assert_eq!(said[2], "check: true \u{2014} passed after one pass");
    assert_eq!(said.len(), 3, "{said:?}");
}

#[test]
fn an_edit_to_the_tasks_own_file_is_counted_from_what_the_pass_found() {
    let said = broken("same").pass("false", |d| {
        std::fs::write(d.join("lib.rs"), "one\nPASS\n")?;
        Ok(())
    });
    assert!(said[1].contains("(+1 \u{2212}1): ~ lib.rs"), "{said:?}");
    assert!(said[1].contains("-TASK\n+PASS"), "{said:?}");
    assert!(said[2].ends_with("\n(one pass was not enough)"), "{said:?}");
}

#[test]
fn a_pass_cut_short_says_what_it_left_and_how_to_undo_it() {
    let b = broken("cut");
    let said = b.pass("true", |d| {
        fix(d)?;
        anyhow::bail!("no planner")
    });
    let head = "task #7 repair pass failed \u{b7} 1 file changed";
    assert!(said[1].starts_with(head), "{said:?}");
    assert!(
        said[1].contains("puts back the task's edits too"),
        "{said:?}"
    );
    assert!(said[2].starts_with("check: true"), "{said:?}");
    let b = broken("stop");
    let said = b.pass("true", |d| {
        b.session.cancel.store(true, Ordering::Relaxed);
        fix(d)
    });
    let head = "task #7 repair pass stopped \u{b7} 1 file changed";
    assert!(said[1].starts_with(head), "{said:?}");
    assert!(
        said[1].contains("puts back the task's edits too"),
        "{said:?}"
    );
    assert_eq!(said.len(), 2, "a stop starts no check: {said:?}");
}

#[test]
fn a_pass_that_changed_nothing_says_so_under_the_verdict() {
    let b = broken("idle");
    let said = b.pass("true", |_| Ok(()));
    assert_eq!(said.len(), 2, "no receipt of nothing: {said:?}");
    let verdict = super::super::checkverdict::check_verdict;
    assert_eq!(verdict(&said[1]), Some(true), "{said:?}");
    assert!(said[1].ends_with("may be flaky"), "{said:?}");
    let said = b.pass("false", |_| Ok(()));
    assert_eq!(verdict(&said[1]), Some(false), "{said:?}");
    assert!(
        said[1].ends_with("(one pass was not enough: it changed no file git sees)"),
        "{said:?}"
    );
}

/// It died or was stopped before an edit: that is said, and the check is not blamed for it.
#[test]
fn a_pass_cut_short_before_an_edit_says_that_and_not_that_the_check_is_flaky() {
    let said = broken("dead").pass("true", |_| anyhow::bail!("no planner"));
    assert_eq!(said[1], "the repair pass failed before it changed a file");
    assert_eq!(said[2], "check: true \u{2014} passed after one pass");
    let b = broken("halt");
    let said = b.pass("true", |_| {
        b.session.cancel.store(true, Ordering::Relaxed);
        Ok(())
    });
    assert_eq!(said[1], "the repair pass stopped before it changed a file");
    assert_eq!(said.len(), 2, "{said:?}");
}

#[test]
fn outside_git_nothing_is_claimed_either_way() {
    let b = broken("nogit");
    std::fs::remove_dir_all(b.dir.join(".git")).unwrap();
    let said = b.pass("true", |_| Ok(()));
    assert_eq!(said[1], "check: true \u{2014} passed after one pass");
    let said = b.pass("false", |_| Ok(()));
    assert!(said[1].ends_with("\n(one pass was not enough)"), "{said:?}");
}

#[test]
fn the_graph_ends_on_the_pass_that_worked_and_never_counts_one_breakage_twice() {
    let b = broken("graph");
    super::super::recall::record(&b.session.recall, "check: true", Some("failed: broken"));
    b.pass("true", fix);
    assert!(b.passed_last("true"), "its last word is still the failure");
    b.pass("false", fix);
    let turns = super::super::recall::lock(&b.session.recall).stats()[0];
    assert_eq!(turns, 2, "a second failure was written");
}

/// Neither "passed" nor "not enough": the pass may have fixed it. A shell that cannot start ends
/// the same way as a check past its limit, with no verdict.
#[test]
fn a_check_with_no_verdict_after_the_pass_claims_neither() {
    let late = outcome(Err("timed out after 120s; command killed".into()));
    for changed in [Some(true), Some(false), None] {
        let said = verdict("make", &late, changed);
        let want = "check: make \u{2014} did not finish\ntimed out after 120s; command killed\n\
                    (so it is not known whether the pass fixed it)";
        assert_eq!(said, want);
    }
}
