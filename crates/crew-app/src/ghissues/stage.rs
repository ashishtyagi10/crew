//! Where a todo's issue stands in the work, and the one step crew takes to
//! say so on GitHub. The user, 2026-12-01: a `@project` todo becomes an
//! issue, an agent fixes it, and the issue should move to "In review".
//!
//! The stage comes from two facts crew already has: the todo was handed to
//! an agent (`run`), and GitHub links a pull request that closes the issue
//! (the run prompt asks for `Fixes #N`, see `todopane::runprompt`). Crew
//! only steps forward, and only past the stage it set last, so a person who
//! moves the issue by hand is never fought; an issue that already shows the
//! stage (a label; a board card, read card by card) is recorded, not
//! written. Pure: no `gh`.
use serde::{Deserialize, Serialize};

use super::plan::Remote;
use crate::todopane::item::TodoItem;

/// Ordered: a later stage is further along.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Stage {
    InProgress,
    InReview,
}

impl Stage {
    /// The label it is on a repo with no board.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Stage::InProgress => "in progress",
            Stage::InReview => "in review",
        }
    }

    /// A label or board Status, read loosely ("In Review", "in-review").
    /// "Done" is past anything crew sets, so it counts as the last stage.
    fn read(name: &str) -> Option<Stage> {
        match key(name).as_str() {
            "inprogress" => Some(Stage::InProgress),
            "inreview" | "done" => Some(Stage::InReview),
            _ => None,
        }
    }

    /// The board column that IS this stage (not "Done", which `read` folds in).
    pub(crate) fn is_column(self, name: &str) -> bool {
        key(name) == key(self.label())
    }
}

fn key(name: &str) -> String {
    let alnum = name.chars().filter(char::is_ascii_alphanumeric);
    alnum.map(|c| c.to_ascii_lowercase()).collect()
}

/// What the issue already shows, from the same `gh issue view` the sync
/// makes anyway (no extra call per pass).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Progress {
    /// Pull requests GitHub links as closing the issue. Merged and closed
    /// ones are listed too; on an OPEN issue a merged one is rare (it would
    /// have closed it), and an unmerged closed one still counts as review.
    pub prs: usize,
    /// The issue sits on a Projects board: its Status is the board's to
    /// move ([`super::board`]), not a label's.
    pub boarded: bool,
    /// The token could not read the boards, so where it sits is unknown:
    /// no step at all rather than a label on an issue that may be boarded.
    pub blind: bool,
    /// Its labels, lowercased.
    pub labels: Vec<String>,
    /// The furthest stage a label or a board Status already says.
    pub shown: Option<Stage>,
}

/// The fields `gh issue view --json` is asked for, beside state and title.
pub(crate) const FIELDS: &str = "closedByPullRequestsReferences,labels,projectItems";

pub(crate) fn parse(v: &serde_json::Value) -> Progress {
    let list = |k: &str| v.get(k).and_then(|x| x.as_array()).cloned();
    let name = |x: &serde_json::Value, path: &[&str]| {
        path.iter()
            .try_fold(x, |x, k| x.get(k))
            .and_then(|n| n.as_str())
            .map(str::to_string)
    };
    let labels: Vec<String> = list("labels")
        .unwrap_or_default()
        .iter()
        .filter_map(|l| name(l, &["name"]))
        .map(|n| n.to_lowercase())
        .collect();
    let items = list("projectItems").unwrap_or_default();
    let statuses = items.iter().filter_map(|i| name(i, &["status", "name"]));
    let shown = labels.iter().cloned().chain(statuses);
    Progress {
        prs: list("closedByPullRequestsReferences").map_or(0, |p| p.len()),
        boarded: !items.is_empty(),
        blind: false,
        shown: shown.filter_map(|n| Stage::read(&n)).max(),
        labels,
    }
}

#[derive(Debug, PartialEq)]
pub(crate) enum Act {
    /// Put the stage's label on the issue.
    Label(Stage),
    /// Move the issue's card on its boards.
    Board(Stage),
    /// GitHub says it already: only remember it.
    Record(Stage),
}

/// The step for this todo, if any.
pub(crate) fn decide(it: &TodoItem, r: &Remote) -> Option<Act> {
    let issue = it.issue.as_ref()?;
    if it.done || !r.open || r.progress.blind {
        return None;
    }
    let want = if r.progress.prs > 0 {
        Stage::InReview
    } else if it.run.is_some() {
        Stage::InProgress
    } else {
        return None;
    };
    if issue.stage.is_some_and(|s| s >= want) {
        return None;
    }
    // A board's card is read card by card ([`super::board::pick`] leaves
    // one already there): `shown` is the furthest of ALL the boards, and one
    // card at In review must not keep another board's card in Backlog.
    if r.progress.boarded {
        return Some(Act::Board(want));
    }
    if r.progress.shown.is_some_and(|s| s >= want) {
        return Some(Act::Record(want));
    }
    Some(Act::Label(want))
}

#[cfg(test)]
#[path = "stage_tests.rs"]
mod tests;
