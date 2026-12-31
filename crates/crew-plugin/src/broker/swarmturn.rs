//! What a swarm turn leaves in the pane's thread (`broker::thread`): the one
//! answer the user read. That is the lead's closing answer when one was
//! written (`swarmanswer::combine`); otherwise the sinks' own replies WERE
//! the answer — one sink, its output whole; several, each under its title
//! and held to the same budgets every reader of a run's outputs uses. A
//! child of `swarm`, so `broker` items are reached through `crate::broker::`.
use crate::PluginEvent;
use crew_hive::{TaskGraph, TaskResult};

use super::swarmanswer::{outputs, parts};
use super::swarmgap::Gap;

/// The answer to record, or `None` when the run produced nothing to show —
/// which is not a turn (a cancelled run, or one where nothing finished, never
/// reaches here). A run with a `gap` is its answer or nothing: that answer
/// names what failed, and the sinks alone would be remembered as the whole.
pub(super) fn reply(
    answer: Option<String>,
    graph: &TaskGraph,
    results: &[TaskResult],
    gap: &Gap,
) -> Option<String> {
    if answer.is_some() || !gap.is_empty() {
        return answer;
    }
    let is_sink = |r: &&TaskResult| !graph.tasks().iter().any(|s| s.deps.contains(&r.task));
    let sinks = parts(graph, results.iter().filter(is_sink));
    match sinks.as_slice() {
        [] => None,
        [(_, one)] => Some(one.clone()).filter(|s| !s.trim().is_empty()),
        _ => Some(outputs(&sinks).trim().to_owned()),
    }
}

/// The answer for a reader who wants one (`wholeanswer`), when no card holds it: nobody merged
/// the parts, and either several stand side by side or a task failed. A part a finished task
/// built on is in that task's, so only the last of each line counts.
pub(super) fn unmerged(
    answer: Option<&str>,
    graph: &TaskGraph,
    results: &[TaskResult],
    gap: &Gap,
) -> Option<PluginEvent> {
    let is_end = |r: &&TaskResult| {
        let uses = |s: &TaskResult| graph.get(s.task).is_some_and(|t| t.deps.contains(&r.task));
        !results.iter().any(uses)
    };
    let last = parts(graph, results.iter().filter(is_end));
    (answer.is_none() && (last.len() > 1 || !gap.is_empty()))
        .then(|| crate::broker::wholeanswer::swarm(&last, !gap.is_empty()))
}

#[cfg(test)]
#[path = "swarmturn_tests.rs"]
mod tests;
