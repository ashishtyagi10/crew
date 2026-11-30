use super::*;

use crate::broker::recall::block::block;
use crate::broker::recall::node::Node;
use crate::broker::recall::Recall;

const NOW: u64 = 1_700_000_000_000;
const DAY: u64 = 86_400_000;

fn own(text: &str) -> Option<&'static str> {
    status(text, "o/r", "12", true)
}

#[test]
fn a_status_word_before_the_reference() {
    assert_eq!(own("Fixes #12 in nav.rs"), Some("fixed"));
    assert_eq!(own("we closed o/r#12 today"), Some("closed"));
    assert_eq!(own("merged PR #12"), Some("merged"));
    assert_eq!(own("closed pull request #12"), Some("closed"));
    assert_eq!(own("Resolves: #12"), Some("resolved"));
    assert_eq!(
        own("reopen https://github.com/o/r/issues/12"),
        Some("reopened")
    );
    assert_eq!(own("opened github.com/o/r/pull/12"), Some("opened"));
}

#[test]
fn a_status_word_after_the_reference() {
    assert_eq!(own("#12 is fixed now"), Some("fixed"));
    assert_eq!(own("o/r#12 was merged."), Some("merged"));
    assert_eq!(own("#12 fixed"), None, "needs is/was");
    assert_eq!(own("#12 then merged"), None);
}

#[test]
fn only_this_issue_and_only_next_to_it() {
    assert_eq!(own("fix #13"), None);
    assert_eq!(own("fix #123"), None);
    assert_eq!(own("fix #12x"), None);
    assert_eq!(own("fix x/y#12"), None, "another repo's #12");
    assert_eq!(own("fix xo/r#12"), None);
    assert_eq!(own("please look at #12"), None);
    assert_eq!(own("unfixed #12"), None);
    assert_eq!(own("fix the thing, see #12"), None);
    assert_eq!(own("fix #13, closed #12"), Some("closed"));
    assert_eq!(own("closed #12, then reopened #12"), Some("reopened"));
    assert_eq!(own("reopened #12, then closed #12"), Some("closed"));
}

#[test]
fn review_cases_negation_glue_unicode_and_hosts() {
    for t in ["closed — #12", "fixed “#12”", "✅ #12", "done → #12"] {
        let _ = own(t); // must not panic on a multibyte char before the ref
    }
    assert_eq!(own("closed — #12"), None);
    // Another ref's tail: the word before the match is `oo`/`x`/`abc`, not a status.
    assert_eq!(own("reopened oo/r#12"), None, "another repo's tail");
    assert_eq!(own("closed x/y#12"), None);
    assert_eq!(own("fixed abc#12"), None);
    assert_eq!(own("not fixed #12"), None);
    assert_eq!(own("isn't closed #12"), None);
    assert_eq!(
        own("an open issue #12"),
        None,
        "open is a state word, not an event"
    );
    assert_eq!(
        own("closed https://www.github.com/o/r/issues/12"),
        Some("closed")
    );
}

#[test]
fn a_bare_number_needs_the_own_repo() {
    assert_eq!(status("#12 is fixed", "o/r", "12", false), None);
    assert_eq!(status("fixes #12", "o/r", "12", false), None);
    assert_eq!(status("fixes o/r#12", "o/r", "12", false), Some("fixed"));
}

fn graph(own: Option<&str>) -> Recall {
    let mut r = Recall::default();
    r.g.own = own.map(str::to_owned);
    r
}

/// Record a turn and stamp it `ms`, so the clock is the test's.
fn turn(r: &mut Recall, ask: &str, ans: &str, ms: u64) {
    r.record(ask, ans);
    let (_, n) =
        r.g.nodes()
            .filter(|(_, n)| n.kind == Kind::Turn)
            .last()
            .unwrap();
    let n = Node {
        last_ms: ms,
        ..n.clone()
    };
    r.g.put(n);
}

fn said(r: &Recall) -> Option<String> {
    let id = r.g.find(Kind::Issue, "o/r#12")?;
    of(&r.g, id, NOW)
}

#[test]
fn the_newest_turn_that_says_something_wins() {
    let mut r = graph(Some("o/r"));
    turn(&mut r, "closed o/r#12", "ok", NOW - 3 * DAY);
    turn(&mut r, "what about o/r#12", "no idea", NOW - DAY);
    assert_eq!(said(&r).as_deref(), Some("said closed 3d ago"));
    turn(
        &mut r,
        "reopened #12, it came back",
        "ok",
        NOW - 2 * 3_600_000,
    );
    assert_eq!(said(&r).as_deref(), Some("said reopened 2h ago"));
}

#[test]
fn nothing_said_means_no_item() {
    let mut r = graph(None);
    turn(&mut r, "look at o/r#12 and #12 fixed", "ok", NOW);
    assert_eq!(said(&r), None);
}

#[test]
fn the_wording_of_when_is_the_blocks() {
    let mut r = graph(Some("o/r"));
    for ms in [NOW - 5 * 60_000, NOW - 2 * DAY, NOW - 30 * DAY] {
        let mut r2 = graph(Some("o/r"));
        turn(&mut r2, "fixes #12", "ok", ms);
        assert_eq!(said(&r2), Some(format!("said fixed {}", ago(ms, NOW))));
    }
    turn(&mut r, "fixes #12", "ok", NOW);
    assert_eq!(said(&r).as_deref(), Some("said fixed just now"));
}

#[test]
fn the_known_line_leads_with_it() {
    let mut r = graph(Some("o/r"));
    turn(
        &mut r,
        "nav.rs bug, see o/r#12",
        "looking at nav.rs",
        NOW - 3 * DAY,
    );
    turn(
        &mut r,
        "closed o/r#12, thanks @octocat",
        "done",
        NOW - 2 * DAY,
    );
    let b = block(&r.g, "o/r#12", &[], NOW, 1024).expect("a recall");
    let last = b.text.lines().last().unwrap();
    assert!(
        last.starts_with("Known: o/r#12 (said closed 2d ago, 2 turns, files nav.rs)"),
        "{last}"
    );
    assert!(last.contains(" \u{b7} @octocat (1 turn)"), "{last}");
    assert_eq!(b.knows, ["o/r#12", "@octocat"]);
}
