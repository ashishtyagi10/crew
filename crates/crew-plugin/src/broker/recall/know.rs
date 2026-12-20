//! `sys:know`'s answer: what the graph holds about one named node. The
//! `Known:` line (`known`) answers it for the entities a task names, in one
//! clipped line; this answers it on demand, for one name, at length.
use std::collections::HashMap;

use crate::broker::wording::count;

use super::super::block::ago;
use super::super::extract::entities;
use super::super::graph::Graph;
use super::super::node::{Kind, NodeId};
use super::super::query::asked_of;
use super::super::{now_ms, samefile, Recall, SharedRecall};
use super::said;

#[path = "knowtool.rs"]
pub(crate) mod tool;

/// The answer's size, in chars.
const CAP: usize = 1200;
/// Turns quoted, newest first.
const TURNS: usize = 3;
/// Files and other entities listed.
const LISTED: usize = 4;
/// Chars of a turn's request quoted.
const ASKED: usize = 110;

/// What memory knows of `name`, or one line saying it knows nothing.
pub(crate) fn know(r: &SharedRecall, name: &str) -> String {
    super::super::lock(r).know(name, now_ms())
}

impl Recall {
    pub(crate) fn know(&self, name: &str, now: u64) -> String {
        let name = name
            .trim()
            .trim_matches(|c| matches!(c, '`' | '"' | '\'' | '<' | '>'));
        if !self.on {
            return "memory is off (CREW_RECALL=0)".into();
        }
        match resolve(&self.g, name) {
            Some(id) => clip(about(&self.g, id, now)),
            None => missed(&self.g, name),
        }
    }
}

/// A miss, with the names memory does hold, newest first: the agent asked
/// because a name came up, and a bare "nothing" sends it guessing spellings.
fn missed(g: &Graph, name: &str) -> String {
    let mut held: Vec<_> = g
        .nodes()
        .filter(|(_, n)| matches!(n.kind, Kind::Issue | Kind::Repo | Kind::Person))
        .map(|(_, n)| (n.last_ms, n.text.clone()))
        .collect();
    held.sort_by(|a, b| b.cmp(a));
    // A repo one of its issues already names is said twice (the `Known:` line's rule).
    let issues: Vec<String> = held
        .iter()
        .filter_map(|(_, t)| entities::repo_of(t))
        .map(str::to_lowercase)
        .collect();
    held.retain(|(_, t)| t.contains('#') || !issues.contains(&t.to_lowercase()));
    let held: Vec<String> = held.into_iter().take(LISTED).map(|(_, t)| t).collect();
    match held.is_empty() {
        true => format!("nothing remembered about {name}"),
        false => format!(
            "nothing remembered about {name}; memory holds {}",
            held.join(", ")
        ),
    }
}

/// The node `name` means: an entity first (as written, or found in it, so a
/// bare `#12` is the project's own), then a file (a bare name too), then a topic.
fn resolve(g: &Graph, name: &str) -> Option<NodeId> {
    let found = entities::find_in(name, g.own.as_deref());
    // An issue memory never saw is a miss, not its repo: `find_in` adds the
    // repo beside every issue, and "repo o/r" would answer a question not asked.
    let issue = found.iter().find(|e| e.kind == Kind::Issue);
    if issue.is_some_and(|e| g.find(Kind::Issue, &e.key).is_none()) {
        return None;
    }
    let named = |k: Kind| {
        g.find(k, name).or_else(|| {
            found
                .iter()
                .find_map(|e| g.find(e.kind, &e.key).filter(|_| e.kind == k))
        })
    };
    [Kind::Issue, Kind::Repo, Kind::Person]
        .into_iter()
        .find_map(named)
        .or_else(|| samefile::id(g, &name.to_lowercase()))
        .or_else(|| g.find(Kind::Topic, name))
}

fn turns_of(g: &Graph, id: NodeId) -> Vec<NodeId> {
    let mut t: Vec<NodeId> = g
        .neighbors(id)
        .map(|(n, _)| n)
        .filter(|n| g.node(*n).is_some_and(|n| n.kind == Kind::Turn))
        .collect();
    t.sort_by_key(|n| std::cmp::Reverse((g.node(*n).map_or(0, |n| n.last_ms), *n)));
    t
}

/// The `LISTED` most frequent names among the turns' neighbours of `kinds`
/// (never `skip`), as `(text, count)`, most first.
fn around(g: &Graph, turns: &[NodeId], kinds: &[Kind], skip: NodeId, base: bool) -> Vec<String> {
    let mut tally: HashMap<String, usize> = HashMap::new();
    for t in turns {
        for (n, _) in g.neighbors(*t) {
            let Some(n) = g.node(n).filter(|x| kinds.contains(&x.kind)) else {
                continue;
            };
            if g.find(n.kind, &n.key) == Some(skip) {
                continue;
            }
            let text = match base {
                true => n.text.rsplit('/').next().unwrap_or(&n.text),
                false => &n.text,
            };
            *tally.entry(text.to_owned()).or_default() += 1;
        }
    }
    let mut v: Vec<(String, usize)> = tally.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v.into_iter().take(LISTED).map(|(n, _)| n).collect()
}

fn about(g: &Graph, id: NodeId, now: u64) -> String {
    let n = g.node(id).expect("resolved");
    let turns = turns_of(g, id);
    let mut head = format!("{} {}", n.kind, n.text);
    if n.kind == Kind::Issue {
        head.extend(said::of(g, id, now).map(|s| format!(" ({s})")));
    }
    let mut out = vec![format!("{head}: {}", count(turns.len(), "turn"))];
    for t in turns.iter().take(TURNS).filter_map(|t| g.node(*t)) {
        let asked: String = asked_of(&t.text).chars().take(ASKED).collect();
        out.push(format!("- {}: {asked}", ago(t.last_ms, now)));
    }
    let mut list = |label: &str, v: Vec<String>| {
        if !v.is_empty() {
            out.push(format!("{label}: {}", v.join(", ")));
        }
    };
    list("files", around(g, &turns, &[Kind::File], id, true));
    if n.kind == Kind::Repo {
        let issues = g
            .neighbors(id)
            .filter_map(|(i, _)| g.node(i).filter(|i| i.kind == Kind::Issue));
        let mut v: Vec<String> = issues.map(|i| i.text.clone()).collect();
        v.sort();
        list("issues", v.into_iter().take(LISTED).collect());
    }
    // An issue's own repo, a repo's own issues: said already, or listed above.
    let kin = |w: &String| match n.kind {
        Kind::Issue => entities::repo_of(&n.text).is_some_and(|r| r.eq_ignore_ascii_case(w)),
        Kind::Repo => w.to_lowercase().starts_with(&format!("{}#", n.key)),
        _ => false,
    };
    let kinds = [Kind::Person, Kind::Repo, Kind::Issue];
    let mut with = around(g, &turns, &kinds, id, false);
    with.retain(|w| !kin(w));
    list("with", with);
    out.join("\n")
}

fn clip(s: String) -> String {
    match s.chars().count() > CAP {
        true => format!("{}\u{2026}", s.chars().take(CAP - 1).collect::<String>()),
        false => s,
    }
}

#[cfg(test)]
#[path = "know_tests.rs"]
mod tests;
