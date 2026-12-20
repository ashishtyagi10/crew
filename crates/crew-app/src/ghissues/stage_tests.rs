use serde_json::json;

use super::*;
use crate::todopane::item::{TodoIssue, TodoRun};

fn todo(run: bool, stage: Option<Stage>) -> TodoItem {
    TodoItem {
        id: 1,
        title: "fix it".into(),
        run: run.then(TodoRun::default),
        issue: Some(TodoIssue {
            repo: "me/crew".into(),
            number: 9,
            open: true,
            stage,
            ..TodoIssue::default()
        }),
        ..TodoItem::default()
    }
}

fn remote(v: serde_json::Value) -> Remote {
    Remote {
        title: "fix it".into(),
        open: true,
        progress: parse(&v),
    }
}

fn pr() -> serde_json::Value {
    json!({"closedByPullRequestsReferences": [{"number": 12}]})
}

#[test]
fn a_run_puts_it_in_progress_and_a_pull_request_in_review() {
    let none = remote(json!({}));
    assert_eq!(decide(&todo(false, None), &none), None);
    assert_eq!(
        decide(&todo(true, None), &none),
        Some(Act::Label(Stage::InProgress))
    );
    let pr = remote(pr());
    assert_eq!(
        decide(&todo(false, None), &pr),
        Some(Act::Label(Stage::InReview))
    );
    assert_eq!(
        decide(&todo(true, Some(Stage::InProgress)), &pr),
        Some(Act::Label(Stage::InReview))
    );
}

#[test]
fn a_stage_is_set_once_and_never_backwards() {
    let none = remote(json!({}));
    assert_eq!(decide(&todo(true, Some(Stage::InProgress)), &none), None);
    // In review, then the pull request was closed: no step back.
    assert_eq!(decide(&todo(true, Some(Stage::InReview)), &none), None);
    assert_eq!(
        decide(&todo(true, Some(Stage::InReview)), &remote(pr())),
        None
    );
}

#[test]
fn a_done_todo_or_a_closed_issue_takes_no_stage() {
    let mut done = todo(true, None);
    done.done = true;
    assert_eq!(decide(&done, &remote(pr())), None);
    let mut closed = remote(pr());
    closed.open = false;
    assert_eq!(decide(&todo(true, None), &closed), None);
}

#[test]
fn what_github_shows_already_is_only_recorded() {
    let labelled = remote(json!({"labels": [{"name": "In Review"}]}));
    assert_eq!(
        decide(&todo(true, None), &labelled),
        Some(Act::Record(Stage::InProgress))
    );
    // On a board the cards are read one by one (`board::pick`), since
    // one board at Done says nothing of the issue's other boards.
    let board = json!({"closedByPullRequestsReferences": [{}],
        "projectItems": [{"status": {"name": "Done"}, "title": "RDACTD"}]});
    assert_eq!(
        decide(&todo(true, None), &remote(board)),
        Some(Act::Board(Stage::InReview))
    );
}

#[test]
fn an_issue_on_a_board_moves_its_card_not_a_label() {
    let board = json!({"closedByPullRequestsReferences": [{}],
        "projectItems": [{"status": {"name": "In progress"}, "title": "RDACTD"}]});
    let mut r = remote(board);
    assert!(r.progress.boarded);
    assert_eq!(r.progress.shown, Some(Stage::InProgress));
    assert_eq!(
        decide(&todo(true, None), &r),
        Some(Act::Board(Stage::InReview))
    );
    // A token that cannot read boards: no step, not even a label.
    r.progress.blind = true;
    assert_eq!(decide(&todo(true, None), &r), None);
    let mut plain = remote(pr());
    plain.progress.blind = true;
    assert_eq!(decide(&todo(true, None), &plain), None);
}

#[test]
fn the_view_reads_pull_requests_labels_and_board() {
    // The shape `gh issue view --json` gave on rdactd, 2026-12-20.
    let p = parse(&json!({
        "closedByPullRequestsReferences": [{"number": 855, "url": "u"}],
        "labels": [{"name": "Bug"}, {"name": "in-progress"}],
        "projectItems": [{"status": {"optionId": "9", "name": "Backlog"}, "title": "B"}],
    }));
    assert_eq!(p.prs, 1);
    assert!(p.boarded);
    assert_eq!(p.labels, ["bug", "in-progress"]);
    assert_eq!(p.shown, Some(Stage::InProgress));
    assert_eq!(parse(&json!({})), Progress::default());
}

#[test]
fn the_stage_round_trips_through_the_todo_file() {
    let i = TodoIssue {
        stage: Some(Stage::InReview),
        ..TodoIssue::default()
    };
    let text = toml::to_string(&i).unwrap();
    assert!(text.contains("stage = \"in_review\""), "{text}");
    assert_eq!(toml::from_str::<TodoIssue>(&text).unwrap(), i);
    let old: TodoIssue = toml::from_str("repo = \"me/crew\"\nnumber = 3\n").unwrap();
    assert_eq!(old.stage, None);
}
