//! A shell in its own size draws no row marks on its border, and none
//! answers a click: the marks stand on the frame's rows, which its content
//! no longer shares. On the rig of `fixwithsmith`'s tests.
use crate::fixwithsmith::tests::{app_after, CELL, OUT};
use crew_render::TextSize;

/// Marks drawn in the alarm colour on pane 0's card.
fn alarms(app: &mut crate::app::CrewApp) -> usize {
    let bell = crew_theme::theme().bell;
    let scenes = app.build_frame();
    let card = scenes
        .iter()
        .find(|s| s.glass && s.stretch)
        .expect("the card");
    card.paint.iter().filter(|p| p.color == bell).count()
}

#[test]
fn a_shell_in_its_own_size_draws_and_answers_no_row_marks() {
    let mut app = app_after("cargo test", OUT, 101);
    assert!(
        alarms(&mut app) > 0,
        "a failed block is marked at the window's size"
    );
    super::set(app.panes[0].uid, Some(20.0));
    super::resolve(&app.panes, 1.0, |px| TextSize::measured(px, 1.25, 1.0));
    assert_eq!(alarms(&mut app), 0);
    let rect = app.pane_hit_rects()[0].1;
    for r in 0..40u16 {
        app.cursor = (
            rect.x + CELL.0 / 2.0,
            rect.y + (f32::from(r) + 0.5) * CELL.1,
        );
        assert_eq!(app.failed_mark_at_cursor(), None, "row {r}");
    }
}

#[test]
fn typed_in_the_bar_it_reaches_the_focused_shell() {
    let mut app = app_after("ls", "a b\r\n", 0);
    app.focused = 0;
    assert!(!app.submit_input("/font pane 20".to_string()));
    assert_eq!(super::pt(&app.panes[0]), Some(20.0));
    assert!(!app.submit_input("/font pane reset".to_string()));
    assert_eq!(super::pt(&app.panes[0]), None);
}
