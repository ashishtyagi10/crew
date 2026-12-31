use super::{reply, Gap};
use crew_hive::{AgentKind, ModelTier, TaskGraph, TaskId, TaskResult, TaskSpec};

fn spec(id: u64, title: &str, deps: &[u64]) -> TaskSpec {
    TaskSpec {
        id: TaskId(id),
        title: title.into(),
        agent: AgentKind::Api { system: None },
        model: ModelTier::Standard,
        deps: deps.iter().map(|d| TaskId(*d)).collect(),
        prompt: title.into(),
        specialty: String::new(),
        expertise: String::new(),
    }
}

fn done(id: u64, output: &str) -> TaskResult {
    TaskResult {
        task: TaskId(id),
        output: output.into(),
        success: true,
    }
}

/// `gather` feeds `left` and `right`; nothing merges them — two sinks.
fn diamond() -> TaskGraph {
    TaskGraph::new(vec![
        spec(0, "gather", &[]),
        spec(1, "left", &[0]),
        spec(2, "right", &[0]),
    ])
    .unwrap()
}

/// `gather` then `merge` — one sink, whose reply is the answer.
fn chain() -> TaskGraph {
    TaskGraph::new(vec![spec(0, "gather", &[]), spec(1, "merge", &[0])]).unwrap()
}

/// No task failed.
fn clean() -> Gap {
    Gap::default()
}

#[test]
fn the_leads_closing_answer_is_the_turn_when_one_was_written() {
    let results = [done(0, "raw"), done(1, "l"), done(2, "r")];
    let r = reply(
        Some("Both agree: X.".into()),
        &diamond(),
        &results,
        &clean(),
    );
    assert_eq!(r.as_deref(), Some("Both agree: X."));
}

#[test]
fn one_sink_records_its_output_whole_and_not_the_tasks_before_it() {
    let results = [done(0, "the raw notes"), done(1, "the merged answer")];
    let r = reply(None, &chain(), &results, &clean());
    assert_eq!(r.as_deref(), Some("the merged answer"));
}

#[test]
fn two_sinks_record_each_under_its_title_and_skip_the_upstream_task() {
    let results = [
        done(0, "raw"),
        done(1, "left says A"),
        done(2, "right says B"),
    ];
    let r = reply(None, &diamond(), &results, &clean()).unwrap();
    assert!(r.contains("## left\nleft says A"), "{r}");
    assert!(r.contains("## right\nright says B"), "{r}");
    assert!(!r.contains("gather") && !r.contains("raw"), "{r}");
    assert!(!r.starts_with('\n'), "trimmed: {r:?}");
}

#[test]
fn no_results_or_a_blank_sink_is_not_a_turn() {
    assert_eq!(reply(None, &chain(), &[], &clean()), None);
    let results = [done(0, "raw"), done(1, "   ")];
    assert_eq!(reply(None, &chain(), &results, &clean()), None);
}

#[test]
fn a_partial_run_is_its_answer_or_nothing_never_the_sinks_alone() {
    // `right` failed: `left` is the one finished sink, and recording it as
    // the turn would remember half an answer as the whole of one.
    let results = [done(0, "raw"), done(1, "left says A")];
    let gap = super::super::swarmgap::Reasons::default().gap(&diamond(), &[TaskId(2)]);
    assert_eq!(reply(None, &diamond(), &results, &gap), None);
    let r = reply(Some("A; B failed.".into()), &diamond(), &results, &gap);
    assert_eq!(r.as_deref(), Some("A; B failed."));
}

/// The text and whether it is the whole of the answer, when the run says one.
fn unmerged(
    answer: Option<&str>,
    graph: &TaskGraph,
    results: &[TaskResult],
    lost: &[TaskId],
) -> Option<(String, bool)> {
    let gap = super::super::swarmgap::Reasons::default().gap(graph, lost);
    match super::unmerged(answer, graph, results, &gap)? {
        crate::PluginEvent::Answer { text, whole, .. } => Some((text, whole)),
        other => panic!("not an answer: {other:?}"),
    }
}

#[test]
fn parts_nobody_merged_are_the_answer_together() {
    let results = [done(0, "raw"), done(1, "A"), done(2, "B")];
    let both = Some(("## left\nA\n\n## right\nB".to_string(), true));
    assert_eq!(unmerged(None, &diamond(), &results, &[]), both);
    // One card IS the answer: the lead's, or the merge step's.
    assert_eq!(unmerged(Some("X"), &diamond(), &results, &[]), None);
    let results = [done(0, "raw"), done(1, "merged")];
    assert_eq!(unmerged(None, &chain(), &results, &[]), None);
}

#[test]
fn a_run_that_lost_a_task_says_what_finished_and_that_it_is_not_all() {
    let results = [done(0, "raw"), done(1, "A")];
    let left = Some(("A".to_string(), false));
    assert_eq!(unmerged(None, &diamond(), &results, &[TaskId(2)]), left);
    // The merge step failed: what it would have read is the last there is.
    let raw = Some(("raw".to_string(), false));
    assert_eq!(unmerged(None, &chain(), &results[..1], &[TaskId(1)]), raw);
    // The lead's answer named the gap itself.
    assert_eq!(
        unmerged(Some("A; right failed."), &diamond(), &results, &[TaskId(2)]),
        None
    );
}
