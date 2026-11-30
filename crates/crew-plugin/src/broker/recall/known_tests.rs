use super::*;

use crate::broker::recall::block::block;
use crate::broker::recall::node::Rel;
use crate::broker::recall::Recall;

const NOW: u64 = 1_700_000_000_000;

fn fixture() -> Recall {
    let mut r = Recall::default();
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
            "trinverse/jessi#12 and nav.rs once more",
            "done, @octocat reviewed",
        ),
    ] {
        r.record(ask, ans);
    }
    r
}

#[test]
fn a_turn_writes_its_entities_joined_to_it_and_each_issue_to_its_repo() {
    let r = fixture();
    let g = &r.g;
    let issue = g.find(Kind::Issue, "trinverse/jessi#12").expect("issue");
    let repo = g.find(Kind::Repo, "trinverse/jessi").expect("repo");
    let who = g.find(Kind::Person, "@octocat").expect("person");
    assert_eq!(r.stats()[4..], [1, 1, 1], "deduped across turns and sides");
    let of = g.edges().iter().filter(|e| e.rel == Rel::Of);
    assert_eq!(
        of.map(|e| (e.from, e.to)).collect::<Vec<_>>(),
        [(issue, repo)]
    );
    let turns = |id| {
        g.neighbors(id)
            .filter(|(n, _)| g.node(*n).unwrap().kind == Kind::Turn)
    };
    assert_eq!((turns(issue).count(), turns(who).count()), (3, 2));
}

#[test]
fn the_block_ends_with_a_known_line_for_what_the_task_names() {
    let r = fixture();
    let b = block(&r.g, "what about trinverse/jessi#12", &[], NOW, 1024).expect("a recall");
    let last = b.text.lines().last().unwrap();
    assert!(
        last.starts_with("Known: trinverse/jessi#12 (3 turns, files nav.rs"),
        "{last}"
    );
    assert!(last.contains(" \u{b7} @octocat (2 turns"), "{last}");
    assert!(
        !last.contains("Known: trinverse/jessi ("),
        "the repo repeats its issue: {last}"
    );
    assert_eq!(b.text.matches("Known:").count(), 1);
}

#[test]
fn entities_the_recalled_turns_link_are_named_without_the_task_saying_them() {
    let r = fixture();
    let b = block(&r.g, "the nav.rs bug", &[], NOW, 1024)
        .expect("a recall")
        .text;
    assert!(b.contains("Known: trinverse/jessi#12"), "{b}");
}

#[test]
fn at_most_three_entities_and_a_tight_budget_drops_the_line_first() {
    let mut r = fixture();
    r.record("ping @a @b @c @d about trinverse/jessi#12 nav.rs", "ok");
    let b = block(&r.g, "trinverse/jessi#12", &[], NOW, 1024)
        .expect("a recall")
        .text;
    let known = b.lines().last().unwrap();
    assert_eq!(known.matches(" (").count(), 3, "{known}");
    let full = b.chars().count();
    let tight = block(&r.g, "trinverse/jessi#12", &[], NOW, full - 1)
        .expect("a recall")
        .text;
    assert!(!tight.contains("Known:"), "{tight}");
    assert!(tight.chars().count() < full - 1, "{tight}");
    assert!(tight.contains("- "), "the turns survive the cut");
}

#[test]
fn a_graph_without_entities_gets_no_known_line() {
    let mut r = Recall::default();
    r.record("rename the linecap ratchet", "done in linecap.rs");
    let b = block(&r.g, "linecap", &[], NOW, 1024).expect("a recall");
    assert!(!b.text.contains("Known:"), "{}", b.text);
}

#[test]
fn cut_takes_the_known_line_with_the_block() {
    let b = block(&fixture().g, "trinverse/jessi#12", &[], NOW, 1024)
        .unwrap()
        .text;
    let prompt = format!("CARD\n\n{b}\n\nthe task");
    assert_eq!(
        super::super::block::cut(&prompt).as_deref(),
        Some("CARD\n\nthe task")
    );
}
