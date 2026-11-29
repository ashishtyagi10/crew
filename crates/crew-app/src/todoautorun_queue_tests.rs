use super::settle;
use crate::app::CrewApp;
use crate::todoauto::RunOutcome;
use crate::todopane::store;

fn status(app: &CrewApp) -> String {
    app.status.clone().map(|(m, _)| m).unwrap_or_default()
}

#[test]
fn only_a_busy_outcome_goes_back_in_the_queue_with_its_old_time() {
    let mut keep = vec![];
    settle(RunOutcome::Busy, 7, 1234, &mut keep);
    assert_eq!(keep, vec![(7, 1234)], "kept, original queued_ms");
    settle(RunOutcome::Dropped, 8, 1, &mut keep);
    settle(RunOutcome::Started, 9, 1, &mut keep);
    assert_eq!(keep.len(), 1, "dropped and started rows are gone");
}

#[test]
fn a_busy_smith_is_busy_not_dropped_and_auto_says_nothing() {
    let mut app = CrewApp::default();
    let mut pane = crate::app::tests::tests_chat_pane();
    pane.label = Some("crew".into());
    if let crate::pane::PaneContent::Chat(c) = &mut pane.content {
        c.awaiting = true;
    }
    app.panes.push(pane);
    let dir = std::env::temp_dir();
    assert_eq!(app.run_in_smith("t", &dir, true), RunOutcome::Busy);
    assert!(status(&app).is_empty(), "{}", status(&app));
    assert_eq!(app.run_in_smith("t", &dir, false), RunOutcome::Busy);
    assert!(status(&app).contains("busy"), "{}", status(&app));
}

#[test]
fn a_held_row_is_announced_once() {
    let mut app = CrewApp::default();
    app.announce_held(3, "crew", super::WAITS);
    assert!(status(&app).contains("@crew"), "{}", status(&app));
    assert!(status(&app).contains("running agent"), "{}", status(&app));
    app.status = None;
    app.announce_held(3, "crew", super::WAITS);
    assert!(status(&app).is_empty(), "said twice: {}", status(&app));
    app.announce_held(4, "crew", super::WAITS);
    assert!(!status(&app).is_empty(), "another row is news");
}

#[test]
fn the_tick_works_at_most_twice_a_second() {
    let _g = store::test_guard(vec![]);
    let mut app = CrewApp::default();
    app.queue_todo_run(1);
    app.tick_todo_auto();
    assert!(
        app.todo_auto.is_empty(),
        "deleted row gone on the first tick"
    );
    app.queue_todo_run(2);
    app.tick_todo_auto();
    assert_eq!(app.todo_auto.len(), 1, "too soon: left alone");
    app.todo_auto_memo.last_ms = 0;
    app.tick_todo_auto();
    assert!(app.todo_auto.is_empty());
}

#[test]
fn auto_off_clears_the_queue() {
    let mut app = CrewApp::default();
    app.queue_todo_run(1);
    app.todo_auto_command(false);
    assert!(app.todo_auto.is_empty());
}
