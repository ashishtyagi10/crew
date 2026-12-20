//! The `Known:` line: the people, repos and issues a task is about, with what
//! hangs off each. Apart from `block` for the line cap and because it is one
//! question — "which entities, and what do we know of them".
use std::collections::HashMap;

use crate::broker::wording::count;

use super::extract::entities;
use super::graph::Graph;
use super::node::{Kind, NodeId};

#[path = "know.rs"]
pub(crate) mod know;
#[path = "said.rs"]
mod said;

/// What opens the line; `block::cut` takes it away with the rest.
pub(crate) const KNOWN: &str = "Known: ";
/// Entities named on the line.
const MAX: usize = 3;
/// Files named per entity.
const FILES: usize = 2;

fn is_entity(k: Kind) -> bool {
    matches!(k, Kind::Person | Kind::Repo | Kind::Issue)
}

/// The line for `text` and the turns it recalled that is under `left` chars,
/// or `None` when no entity is in play or not even one fits. It names as many
/// entities as fit, [`MAX`] down to one. Named ones first (the task said it), then the ones the recalled
/// turns linked, most-linked first. A repo is dropped when one of its issues
/// is listed: the issue already says it.
pub(crate) fn line(
    g: &Graph,
    text: &str,
    turns: &[NodeId],
    left: usize,
    now: u64,
) -> Option<String> {
    let mut ids: Vec<NodeId> = entities::find_in(text, g.own.as_deref())
        .iter()
        .filter_map(|e| g.find(e.kind, &e.key))
        .collect();
    let mut linked: HashMap<NodeId, usize> = HashMap::new();
    for t in turns {
        for (n, _) in g.neighbors(*t) {
            if g.node(n).is_some_and(|n| is_entity(n.kind)) {
                *linked.entry(n).or_default() += 1;
            }
        }
    }
    let mut more: Vec<(NodeId, usize)> = linked.into_iter().collect();
    more.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    ids.extend(more.into_iter().map(|(n, _)| n));
    let mut seen = std::collections::HashSet::new();
    ids.retain(|id| seen.insert(*id));
    let issues: Vec<String> = ids
        .iter()
        .filter_map(|id| g.node(*id).filter(|n| n.kind == Kind::Issue))
        .map(|n| format!("{}#", n.key.split('#').next().unwrap_or("")))
        .collect();
    ids.retain(|id| {
        let n = g.node(*id).expect("listed above");
        n.kind != Kind::Repo || !issues.contains(&format!("{}#", n.key))
    });
    let parts: Vec<String> = ids
        .iter()
        .filter_map(|id| describe(g, *id, now))
        .take(MAX)
        .collect();
    (1..=parts.len()).rev().find_map(|n| {
        let line = format!("{KNOWN}{}", parts[..n].join(" \u{b7} "));
        (line.chars().count() < left).then_some(line)
    })
}

/// The entity names on a `Known:` line, in order: what the pane's context
/// line says, read back from the line itself so the two cannot disagree.
pub(crate) fn names(line: &str) -> Vec<String> {
    let body = line.strip_prefix(KNOWN).unwrap_or(line);
    body.split(" \u{b7} ")
        .filter_map(|p| p.split(" (").next())
        .map(str::to_owned)
        .collect()
}

/// `name (said closed 2d ago, 3 turns, files nav.rs)`: for an issue what was
/// last said of it, then how many turns joined to the
/// entity and the files those turns touched most.
fn describe(g: &Graph, id: NodeId, now: u64) -> Option<String> {
    let name = g.node(id)?.text.clone();
    let turns: Vec<NodeId> = g
        .neighbors(id)
        .map(|(n, _)| n)
        .filter(|n| g.node(*n).is_some_and(|n| n.kind == Kind::Turn))
        .collect();
    let mut files: HashMap<String, usize> = HashMap::new();
    for t in &turns {
        for (n, _) in g.neighbors(*t) {
            if let Some(f) = g.node(n).filter(|f| f.kind == Kind::File) {
                let base = f.text.rsplit('/').next().unwrap_or(&f.text);
                *files.entry(base.to_owned()).or_default() += 1;
            }
        }
    }
    let mut files: Vec<(String, usize)> = files.into_iter().collect();
    files.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let names: Vec<String> = files.into_iter().take(FILES).map(|(f, _)| f).collect();
    let mut what: Vec<String> = Vec::new();
    if g.node(id)?.kind == Kind::Issue {
        what.extend(said::of(g, id, now));
    }
    what.push(count(turns.len(), "turn"));
    if !names.is_empty() {
        what.push(format!("files {}", names.join(", ")));
    }
    Some(format!("{name} ({})", what.join(", ")))
}

#[cfg(test)]
#[path = "known_tests.rs"]
mod tests;
