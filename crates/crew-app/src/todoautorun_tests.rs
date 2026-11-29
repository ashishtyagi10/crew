use super::project_busy;
use crate::app::CrewApp;
use crate::todopane::item::{TodoIssue, TodoItem, TodoRun};
use crate::todopane::store;
use std::collections::BTreeSet;

fn item(id: u64, project: Option<&str>) -> TodoItem {
    TodoItem {
        id,
        title: format!("task {id}"),
        project: project.map(str::to_string),
        created_ms: id,
        ..Default::default()
    }
}

fn with_issue(mut it: TodoItem) -> TodoItem {
    it.issue = Some(TodoIssue {
        repo: "a/b".into(),
        number: it.id,
        ..Default::default()
    });
    it
}

fn ran(mut it: TodoItem, pane: &str) -> TodoItem {
    it.run = Some(TodoRun {
        agent: "claude".into(),
        started_ms: 1,
        pane: pane.into(),
    });
    it
}

fn status(app: &CrewApp) -> String {
    app.status.clone().map(|(m, _)| m).unwrap_or_default()
}

fn busy(labels: &[&str]) -> BTreeSet<String> {
    labels.iter().map(|s| s.to_string()).collect()
}

#[test]
fn a_live_run_of_the_same_project_blocks_case_blind() {
    let items = [
        ran(item(1, Some("Crew")), "@Crew \u{b7} claude"),
        item(2, Some("crew")),
    ];
    let live = busy(&["@Crew \u{b7} claude"]);
    assert!(project_busy(&items, &items[1], &live));
}

#[test]
fn an_idle_own_or_other_projects_run_does_not_block() {
    let items = [
        ran(item(1, Some("crew")), "@crew \u{b7} claude"),
        item(2, Some("crew")),
        ran(item(3, Some("other")), "@other \u{b7} claude"),
    ];
    let live = busy(&["@other \u{b7} claude"]);
    assert!(
        !project_busy(&items, &items[1], &live),
        "idle run, other project busy"
    );
    let live = busy(&["@crew \u{b7} claude"]);
    assert!(
        !project_busy(&items, &items[0], &live),
        "its own run is not a rival"
    );
    assert!(
        !project_busy(&items, &item(9, None), &live),
        "no project, no rival"
    );
}

#[test]
fn queueing_twice_keeps_one_entry() {
    let mut app = CrewApp::default();
    app.queue_todo_run(5);
    app.queue_todo_run(5);
    assert_eq!(app.todo_auto.len(), 1);
}

#[test]
fn an_empty_queue_does_nothing() {
    let _g = store::test_guard(vec![]);
    let mut app = CrewApp::default();
    assert!(!app.tick_todo_auto());
}

#[test]
fn deleted_and_done_rows_leave_the_queue_without_a_word() {
    let mut done = item(2, Some("nowhere-such"));
    done.done = true;
    let _g = store::test_guard(vec![done]);
    let mut app = CrewApp::default();
    app.queue_todo_run(1); // deleted
    app.queue_todo_run(2); // done
    assert!(!app.tick_todo_auto());
    assert!(app.todo_auto.is_empty());
    assert!(status(&app).is_empty(), "{}", status(&app));
}

#[test]
fn an_unplaceable_project_is_said_and_dropped_never_asked() {
    let _g = store::test_guard(vec![with_issue(item(1, Some("nowhere-such")))]);
    let mut app = CrewApp {
        cwd: std::env::temp_dir(),
        ..Default::default()
    };
    app.queue_todo_run(1);
    app.tick_todo_auto();
    assert!(
        status(&app).contains("/todo project nowhere-such <dir>"),
        "{}",
        status(&app)
    );
    assert!(app.todo_auto.is_empty(), "a refused row is never retried");
    assert_eq!(app.todo_pending_run, None, "the auto path does not ask");
    assert!(app.input.text.is_empty() && !app.input.focused);
    assert!(app.panes.is_empty());
}

#[test]
fn two_rows_of_one_project_do_not_start_in_the_same_tick() {
    let _g = store::test_guard(vec![
        with_issue(item(1, Some("nowhere-such"))),
        with_issue(item(2, Some("Nowhere-Such"))),
    ]);
    let mut app = CrewApp {
        cwd: std::env::temp_dir(),
        ..Default::default()
    };
    app.queue_todo_run(1);
    app.queue_todo_run(2);
    app.tick_todo_auto();
    let left: Vec<u64> = app.todo_auto.iter().map(|&(i, _)| i).collect();
    assert_eq!(
        left,
        vec![2],
        "the second waits for the first's run to finish"
    );
}

#[test]
fn the_switch_command_says_what_it_did() {
    let mut app = CrewApp::default();
    app.todo_auto_command(false);
    assert!(status(&app).contains("off"), "{}", status(&app));
    app.todo_auto_command(true);
    assert!(status(&app).contains("issue is filed"), "{}", status(&app));
}
