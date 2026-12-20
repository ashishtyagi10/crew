//! A stage step for an issue on a Projects (v2) board: its card's Status
//! moves to the board's own "In progress" / "In review" column. The user,
//! 2026-12-01, of a todo's issue once an agent has fixed it: move it to
//! "In review". Labels serve repos with no board ([`super::stage`]).
//!
//! The ids a move needs (item, project, field, option) come from one
//! GraphQL read made only when [`super::stage::decide`] asks for a step,
//! never on a plain pass. A card moves only from an EARLIER column, by the
//! board's own column order, or from no column: one a person put further
//! along, or in a column crew does not know ("QA", "Blocked" to the right),
//! stays where it is.
use serde_json::Value;

use super::gh::gh;
use super::stage::Stage;
use super::Log;
use crate::applog::LogLevel;
use crate::todopane::item::TodoIssue;

const READ: &str = "query($o:String!,$r:String!,$n:Int!){repository(owner:$o,name:$r){\
issue(number:$n){projectItems(first:20){nodes{id project{id title \
field(name:\"Status\"){... on ProjectV2SingleSelectField{id options{id name}}}} \
fieldValueByName(name:\"Status\"){... on ProjectV2ItemFieldSingleSelectValue{optionId}}}}}}}";

const WRITE: &str = "mutation($p:ID!,$i:ID!,$f:ID!,$v:String!){updateProjectV2ItemFieldValue(\
input:{projectId:$p,itemId:$i,fieldId:$f,value:{singleSelectOptionId:$v}}){projectV2Item{id}}}";

/// One card to move.
#[derive(Debug, PartialEq)]
pub(crate) struct Move {
    pub board: String,
    pub project: String,
    pub item: String,
    pub field: String,
    pub option: String,
    pub column: String,
}

/// The cards to move to `want`'s column, and the boards that have no such
/// column. A card already there or past it is in neither list.
pub(crate) fn pick(v: &Value, want: Stage) -> (Vec<Move>, Vec<String>) {
    let s = |x: &Value, k: &str| x.get(k).and_then(Value::as_str).map(str::to_string);
    let nodes = ["data", "repository", "issue", "projectItems", "nodes"]
        .iter()
        .try_fold(v, |x, k| x.get(k))
        .and_then(Value::as_array);
    let (mut moves, mut lacking) = (Vec::new(), Vec::new());
    for n in nodes.into_iter().flatten() {
        // A null project is a board the token may not see: not crew's.
        let Some(project) = n.get("project").filter(|p| !p.is_null()) else {
            continue;
        };
        let board = s(project, "title").unwrap_or_default();
        let field = project.get("field").filter(|f| !f.is_null());
        let options = field
            .and_then(|f| f.get("options"))
            .and_then(Value::as_array);
        let names: Vec<(String, String)> = options
            .into_iter()
            .flatten()
            .filter_map(|o| Some((s(o, "id")?, s(o, "name")?)))
            .collect();
        let Some(to) = names.iter().position(|(_, name)| want.is_column(name)) else {
            lacking.push(board);
            continue;
        };
        let now = n.get("fieldValueByName").and_then(|f| s(f, "optionId"));
        let at = now.map(|id| names.iter().position(|(o, _)| *o == id));
        // `Some(None)`: a column the read did not list; leave it be.
        if at.is_some_and(|at| at.is_none_or(|at| at >= to)) {
            continue;
        }
        let (Some(project), Some(item), Some(field)) =
            (s(project, "id"), s(n, "id"), field.and_then(|f| s(f, "id")))
        else {
            continue;
        };
        let (option, column) = names[to].clone();
        moves.push(Move {
            board,
            project,
            item,
            field,
            option,
            column,
        });
    }
    (moves, lacking)
}

/// Move the issue's cards to `want` and say so. Tried once per issue and
/// stage per run (`tried`), so a board crew may not write, or one that
/// lacks the column, is not asked again every pass; `Ok(false)` is that
/// skip. `Ok(true)` means no card is left to move (moved, already there or
/// past, or on a board without the column), and the stage is recorded. A
/// failed write still tries the other boards, then errs, so nothing is
/// recorded and the next run (a restart) reads the cards again.
pub(super) fn step(
    issue: &TodoIssue,
    want: Stage,
    tried: &mut std::collections::HashSet<String>,
    log: &Log,
) -> Result<bool, String> {
    let (repo, n) = (&issue.repo, issue.number);
    if !tried.insert(format!("board {repo}#{n} {}", want.label())) {
        return Ok(false);
    }
    let (owner, name) = repo.split_once('/').ok_or(format!("{repo} is no repo"))?;
    let read = |k: &str, v: &str| [String::from("-f"), format!("{k}={v}")];
    let mut args = vec!["api".into(), "graphql".into(), "-f".into()];
    args.push(format!("query={READ}"));
    args.extend(read("o", owner).into_iter().chain(read("r", name)));
    args.extend(["-F".into(), format!("n={n}")]);
    let json = gh(&args.iter().map(String::as_str).collect::<Vec<_>>())?;
    let v: Value = serde_json::from_str(&json).map_err(|e| format!("{repo}#{n}: {e}"))?;
    let (moves, lacking) = pick(&v, want);
    let mut failed = None;
    for m in moves {
        let q = format!("query={WRITE}");
        let set = [("p", &m.project), ("i", &m.item), ("f", &m.field)];
        let mut w = vec!["api".into(), "graphql".into(), "-f".into(), q];
        w.extend(set.iter().flat_map(|(k, v)| read(k, v)));
        w.extend(read("v", &m.option));
        if let Err(e) = gh(&w.iter().map(String::as_str).collect::<Vec<_>>()) {
            failed.get_or_insert(format!("{repo}#{n} on {}: {e}", m.board));
            continue;
        }
        let msg = format!("GitHub issues: {repo}#{n} is {} on {}", m.column, m.board);
        let _ = log.send((LogLevel::Info, msg));
    }
    for b in lacking {
        let msg = format!("GitHub issues: board {b} has no {} column", want.label());
        let _ = log.send((LogLevel::Info, msg));
    }
    failed.map_or(Ok(true), Err)
}

#[cfg(test)]
#[path = "board_tests.rs"]
mod tests;
