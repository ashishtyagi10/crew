use super::*;

use crate::broker::recall::Recall;

/// Two days on from the turns, so every `ago` reads `2d ago`.
fn later() -> u64 {
    now_ms() + 2 * 86_400_000
}

fn fixture() -> Recall {
    let mut r = Recall::default();
    r.g.own = Some("own/repo".into());
    for (ask, ans) in [
        (
            "the nav bug in trinverse/jessi#12 from @octocat",
            "fixed in nav.rs",
        ),
        (
            "again trinverse/jessi#12, check linecap.rs",
            "edited crates/x/nav.rs",
        ),
        (
            "trinverse/jessi#12 is closed, nav.rs once more",
            "closed it, @octocat reviewed",
        ),
        ("fix #7, the scrollbar", "yes, in crates/x/bar.rs"),
    ] {
        r.record(ask, ans);
    }
    r
}

#[test]
fn an_issue_says_its_status_turns_files_and_company() {
    let said = fixture().know("trinverse/jessi#12", later());
    assert!(
        said.starts_with("issue trinverse/jessi#12 (said closed 2d ago): 3 turns\n"),
        "{said}"
    );
    assert!(
        said.contains("- 2d ago: trinverse/jessi#12 is closed, nav.rs once more"),
        "{said}"
    );
    assert_eq!(said.matches("\n- ").count(), 3, "{said}");
    assert!(
        said.lines().nth(1).unwrap().contains("is closed"),
        "newest first: {said}"
    );
    assert!(said.contains("\nfiles: nav.rs, linecap.rs"), "{said}");
    assert!(said.contains("\nwith: @octocat"), "{said}");
}

#[test]
fn a_bare_number_is_the_projects_own_issue_and_names_are_case_blind() {
    let r = fixture();
    assert!(r.know("#7", later()).starts_with("issue own/repo#7"));
    assert_eq!(
        r.know("TRINVERSE/Jessi#12", later()),
        r.know("trinverse/jessi#12", later())
    );
    // An issue never seen is a miss, not its repo (review, round 1).
    for unseen in ["#99", "trinverse/jessi#99"] {
        let said = r.know(unseen, later());
        assert!(
            said.starts_with("nothing remembered about"),
            "{unseen}: {said}"
        );
    }
}

#[test]
fn a_person_lists_the_repos_and_issues_they_were_with() {
    let said = fixture().know("@OctoCat", later());
    assert!(said.starts_with("person @octocat: 2 turns\n"), "{said}");
    assert!(
        said.contains("\nwith: trinverse/jessi, trinverse/jessi#12"),
        "{said}"
    );
}

#[test]
fn a_repo_lists_its_issues() {
    let said = fixture().know("trinverse/jessi", later());
    assert!(said.starts_with("repo trinverse/jessi: 3 turns"), "{said}");
    assert!(said.contains("\nissues: trinverse/jessi#12"), "{said}");
}

#[test]
fn a_file_is_found_by_its_basename_and_a_topic_by_its_word() {
    let r = fixture();
    let said = r.know("bar.rs", later());
    assert!(said.starts_with("file crates/x/bar.rs: 1 turn"), "{said}");
    assert!(said.contains("with: own/repo, own/repo#7"), "{said}");
    assert!(r
        .know("scrollbar", later())
        .starts_with("topic scrollbar: "));
}

#[test]
fn unknown_names_and_a_graph_that_is_off_say_so_in_one_line() {
    let miss = fixture().know(" no-such-thing ", later());
    assert!(
        miss.starts_with("nothing remembered about no-such-thing; memory holds "),
        "{miss}"
    );
    for held in ["own/repo#7", "trinverse/jessi#12", "@octocat"] {
        assert!(miss.contains(held), "{held}: {miss}");
    }
    assert_eq!(
        Recall::default().know("zzz", later()),
        "nothing remembered about zzz"
    );
    assert_eq!(
        Recall::disabled().know("trinverse/jessi#12", later()),
        "memory is off (CREW_RECALL=0)"
    );
}

#[test]
fn the_answer_is_capped() {
    let said = clip("word ".repeat(1000));
    assert_eq!(said.chars().count(), CAP);
    assert!(said.ends_with('\u{2026}'));
    assert_eq!(clip("short".into()), "short");
}

#[test]
fn the_call_wants_a_name_and_reads_the_shared_slot() {
    let slot: SharedRecall = std::sync::Arc::new(std::sync::Mutex::new(fixture()));
    assert!(tool::call(&slot, r#"{"name": "@octocat"}"#)
        .unwrap()
        .starts_with("person @octocat"));
    assert!(tool::call(&slot, "{}").unwrap_err().contains("\"name\""));
    assert!(tool::call(&slot, r#"{"name": " "}"#).is_err());
    assert!(tool::call(&slot, "nope")
        .unwrap_err()
        .contains("not valid JSON"));
}
