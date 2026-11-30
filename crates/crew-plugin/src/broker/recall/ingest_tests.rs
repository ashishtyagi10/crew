use super::*;

use crate::broker::recall::node::{Kind, Rel};
use crate::broker::recall::store;

#[test]
fn one_turn_becomes_a_turn_node_joined_to_its_topics_and_its_files() {
    let mut r = Recall::default();
    r.record(
        "why does the swarm re-plan in crates/crew-hive/src/planner/mod.rs",
        "because the planner replan budget is one",
    );
    assert_eq!(r.stats()[0], 1, "no turn recorded");
    assert!(r.stats()[1] > 0, "no topics recorded");
    assert_eq!(r.stats()[2], 1, "the path was not recorded as a file");
    let id = r.prev.expect("the turn is the spine's head");
    let joined: Vec<Kind> =
        r.g.neighbors(id)
            .filter_map(|(to, _)| r.g.node(to).map(|n| n.kind))
            .collect();
    assert!(
        joined.contains(&Kind::File),
        "the turn did not join its file"
    );
    assert!(
        joined.contains(&Kind::Topic),
        "the turn did not join a topic"
    );
}

#[test]
fn an_unfinished_turn_is_not_remembered() {
    let mut r = Recall::default();
    r.record("a question", "");
    r.record("", "an answer");
    assert_eq!(r.nodes(), 0);
}

#[test]
fn consecutive_turns_are_joined_into_the_sessions_spine() {
    let mut r = Recall::default();
    r.record("first about routing", "done");
    let first = r.prev.expect("a first turn");
    r.record("second about fonts", "done");
    let second = r.prev.expect("a second turn");
    assert!(
        r.g.edges()
            .iter()
            .any(|e| e.from == first && e.to == second && e.rel == Rel::Then),
        "the turns were not joined in order"
    );
}

#[test]
fn a_long_answer_is_clipped_before_it_reaches_the_graph() {
    let mut r = Recall::default();
    r.record("about routing", &"y".repeat(ANSWER_KEPT * 4));
    let text = &r.g.node(r.prev.unwrap()).unwrap().text;
    assert!(
        text.chars().count() < ANSWER_KEPT * 2,
        "{} chars",
        text.len()
    );
    assert!(text.contains("clipped"));
}

#[test]
fn recording_the_same_topic_twice_bumps_it_rather_than_forking_it() {
    let mut r = Recall::default();
    r.record("the router decides the shape", "yes");
    let before = r.stats()[1];
    r.record("the router again", "yes");
    assert_eq!(r.stats()[1], before, "a repeat topic forked a second node");
    let id = r.g.find(Kind::Topic, "router").expect("the topic");
    assert_eq!(r.g.node(id).unwrap().hits, 2);
}

#[test]
fn only_what_changed_is_appended_not_the_whole_graph() {
    let dir = std::env::temp_dir().join(format!("crew-recall-append-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    let mut r = Recall::open_at(&dir);
    for i in 0..6 {
        r.record(&format!("turn {i} about routing"), "done");
    }
    let lines = std::fs::read_to_string(store::path_at(&dir))
        .unwrap()
        .lines()
        .count();
    // Six turns, a handful of records each — a whole-graph dump per turn
    // would already be past a hundred lines here.
    assert!(lines < 80, "{lines} lines written for six turns");
    assert_eq!(store::load(&store::path_at(&dir)).count(Kind::Turn), 6);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn files_changed_by_one_task_reach_each_other_afterwards() {
    let mut r = Recall::default();
    r.record("fix the ratchet", "done");
    r.record_changes(&[
        "crates/crew-app/src/nav.rs".into(),
        "crates/crew-app/line-cap-debt.txt".into(),
    ]);
    // Asking about one file's path should now reach the other, which no
    // amount of reading the turn's TEXT could have told us.
    let block = r
        .context("what else changes with crates/crew-app/src/nav.rs", &[])
        .expect("a recall");
    assert!(block.contains("line-cap-debt.txt"), "{block}");
}

#[test]
fn one_file_changing_alone_says_nothing_about_any_other() {
    let mut r = Recall::default();
    r.record("a task", "done");
    let before = r.stats()[2];
    r.record_changes(&["src/only.rs".into()]);
    assert_eq!(r.stats()[2], before, "a lone file was filed as a co-change");
}

#[test]
fn a_sweeping_refactor_does_not_cross_link_everything_it_touched() {
    let mut r = Recall::default();
    r.record("rename everything", "done");
    let many: Vec<String> = (0..40).map(|i| format!("src/f{i}.rs")).collect();
    r.record_changes(&many);
    assert_eq!(r.stats()[2], CHANGED_MAX, "the cap did not hold");
}

#[test]
fn a_page_a_turn_cited_is_remembered_and_reached_from_the_topic() {
    let mut r = Recall::default();
    r.record(
        "what are rust's lifetime elision rules",
        "Three of them \u{2014} see https://doc.rust-lang.org/reference/lifetime-elision.html",
    );
    assert_eq!(r.stats()[3], 1, "the cited page was not recorded");
    // And a later task about the same subject reaches it.
    let block = r.context("lifetime elision", &[]).expect("a recall");
    assert!(
        block.contains("https://doc.rust-lang.org/reference/lifetime-elision.html"),
        "{block}"
    );
    assert!(block.contains("pages read:"), "{block}");
}

#[test]
fn a_turn_that_cited_nothing_adds_no_pages_and_no_pages_line() {
    let mut r = Recall::default();
    r.record("rename the linecap ratchet", "done, in linecap.rs");
    assert_eq!(r.stats()[3], 0);
    let block = r.context("linecap", &[]).expect("a recall");
    assert!(!block.contains("pages read:"), "{block}");
}
