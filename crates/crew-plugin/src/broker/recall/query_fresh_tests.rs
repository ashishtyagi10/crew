//! The recency weight on recall's ORDER (`query::fresh`): of two turns close
//! in score the newer leads; a clearly stronger one still leads however old.
use super::*;

use crate::broker::recall::node::Rel;

const DAY: u64 = 86_400_000;

/// One turn per `(key, words, ms)`, each linked to its words.
fn graph(turns: &[(&str, &[&str], u64)]) -> Graph {
    let mut g = Graph::default();
    for (key, words, ms) in turns {
        let text = format!("you asked: {key}\ncrew answered: ok");
        let turn = g.touch(Kind::Turn, key, &text, *ms);
        for w in *words {
            let t = g.touch(Kind::Topic, w, w, *ms);
            g.link(turn, t, Rel::Mentions);
        }
    }
    g
}

fn first(g: &Graph, text: &str) -> String {
    let hits = turns(g, text, &[], 4);
    asked_of(&g.node(hits[0].id).expect("hit").text).to_string()
}

/// `old` shares a word two turns use (0.318), `new` one three turns use
/// (0.260): 18% apart, the gap the measured graph's cut fell inside.
fn near_tie(old_ms: u64, new_ms: u64) -> Graph {
    graph(&[
        ("old", &["alpha"], old_ms),
        ("other", &["alpha"], 0),
        ("new", &["beta"], new_ms),
        ("b2", &["beta"], 0),
        ("b3", &["beta"], 0),
    ])
}

#[test]
fn of_two_near_equal_turns_the_newer_one_is_recalled_first() {
    let g = near_tie(0, 365 * DAY);
    let hits = turns(&g, "alpha beta", &[], 8);
    let score = |k: &str| {
        let h = hits
            .iter()
            .find(|h| asked_of(&g.node(h.id).unwrap().text) == k);
        h.expect("recalled").score
    };
    assert!(score("old") > score("new"), "the old turn scores higher");
    assert!(score("new") > score("old") * 0.8, "and the two are near");
    assert_eq!(first(&g, "alpha beta"), "new");
}

#[test]
fn the_same_two_turns_the_same_age_keep_relevance_order() {
    let g = near_tie(365 * DAY, 365 * DAY);
    assert_eq!(first(&g, "alpha beta"), "old");
}

#[test]
fn a_much_stronger_old_turn_still_leads_a_faint_new_one() {
    // `old` is the only turn saying alpha (0.45); `new` shares a word four
    // turns use (0.225): half the score, which no recency can make up.
    let g = graph(&[
        ("old", &["alpha"], 0),
        ("new", &["beta"], 400 * DAY),
        ("b2", &["beta"], 0),
        ("b3", &["beta"], 0),
        ("b4", &["beta"], 0),
    ]);
    assert_eq!(first(&g, "alpha beta"), "old");
}

#[test]
fn freshness_is_a_quarter_at_most_and_halves_every_thirty_days() {
    assert!((fresh(0) - 1.25).abs() < 1e-6);
    assert!((fresh(30 * DAY) - 1.125).abs() < 1e-6);
    assert!(fresh(3650 * DAY) - 1.0 < 1e-3);
}
