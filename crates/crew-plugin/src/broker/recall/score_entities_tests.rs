use super::*;

use crate::broker::recall::node::Rel;
use crate::broker::recall::query::turns;

/// An entity of `kind` named `key` on turns `0..d`, plus topic `alpha` on turn 0.
fn named(kind: Kind, key: &str, d: usize) -> Graph {
    let mut g = Graph::default();
    let a = g.touch(Kind::Topic, "alpha", "alpha", 0);
    let t0 = g.touch(Kind::Turn, "0", "turn 0", 0);
    g.link(t0, a, Rel::Mentions);
    let e = g.touch(kind, key, key, 0);
    for i in 0..d {
        let turn = g.touch(Kind::Turn, &i.to_string(), &format!("turn {i}"), i as u64);
        g.link(turn, e, Rel::Mentions);
    }
    g
}

#[test]
fn an_entity_on_many_turns_does_not_outrank_a_specific_topic() {
    for (kind, key) in [
        (Kind::Person, "@big"),
        (Kind::Repo, "o/r"),
        (Kind::Issue, "o/r#1"),
    ] {
        let g = named(kind, key, 300);
        assert!(turns(&g, key, &[], 4).is_empty(), "{key} alone recalled");
        let got: Vec<_> = turns(&g, &format!("alpha {key}"), &[], 4);
        let first = got.first().map(|h| g.node(h.id).unwrap().key.clone());
        assert_eq!(first.as_deref(), Some("0"), "{key}");
        assert_eq!(got.len(), 1, "{key} pulled in its own history");
    }
    // A rare entity still recalls its turns.
    assert!(!turns(&named(Kind::Person, "@big", 3), "@big", &[], 4).is_empty());
}

#[test]
fn naming_one_issue_does_not_pull_its_whole_repo() {
    let mut g = Graph::default();
    let repo = g.touch(Kind::Repo, "o/r", "o/r", 0);
    let issue = g.touch(Kind::Issue, "o/r#1", "o/r#1", 0);
    g.link(issue, repo, Rel::Of);
    for i in 0..300u64 {
        let t = g.touch(Kind::Turn, &i.to_string(), "t", i);
        g.link(t, repo, Rel::Mentions);
        if i < 2 {
            g.link(t, issue, Rel::Mentions);
        }
    }
    assert_eq!(turns(&g, "o/r#1", &[], 8).len(), 2);
}
