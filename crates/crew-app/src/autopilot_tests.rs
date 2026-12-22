use super::*;

#[test]
fn away_is_long_idle_or_another_window() {
    let now = 10 * AWAY_AFTER_MS;
    assert!(!away(now, now - 1_000, Some(true)), "typing a second ago");
    assert!(!away(now, now - AWAY_AFTER_MS + 1, None));
    assert!(away(now, now - AWAY_AFTER_MS, Some(true)));
    assert!(away(now, now, Some(false)), "the window is not focused");
}

#[test]
fn the_hourly_cap_pauses_it() {
    let mut ap = Autopilot::new("ship it");
    for n in 0..MAX_PER_HOUR as u64 {
        assert_eq!(ap.limit(n, 1_000), None);
        ap.answered(n, 1_000, format!("answer {n}"));
    }
    assert!(ap.limit(999, 2_000).is_some());
    assert!(ap.paused.is_some());
    // An hour on, the old answers no longer count against it.
    let mut ap = Autopilot::new("ship it");
    for n in 0..MAX_PER_HOUR as u64 {
        ap.answered(n, 0, String::new());
    }
    assert_eq!(ap.limit(999, HOUR_MS), None);
}

#[test]
fn the_same_question_again_and_again_is_a_loop() {
    let mut ap = Autopilot::new("g");
    for _ in 0..MAX_REPEATS {
        assert_eq!(ap.limit(7, 0), None);
        ap.answered(7, 0, String::new());
    }
    assert!(ap.limit(7, 0).is_some());
    // A different question is not the loop.
    assert_eq!(ap.limit(8, 0), None);
}

#[test]
fn a_blink_above_the_tail_is_the_same_screen() {
    let mut a: Vec<String> = (0..20).map(|i| format!("row {i}")).collect();
    let h = screen_hash(&a);
    a[0] = "blinked".into();
    assert_eq!(screen_hash(&a), h);
    a[19] = "the question moved".into();
    assert_ne!(screen_hash(&a), h);
}

#[test]
fn the_screen_just_answered_waits_for_a_redraw() {
    let mut ap = Autopilot::new("g");
    ap.answered(7, 0, String::new());
    assert!(ap.settling(7), "same screen right after the answer");
    assert!(!ap.settling(8), "the agent redrew");
    assert!(!ap.settling(7), "the dialog came back: a real second ask");
}

#[test]
fn a_handoff_is_forgotten_once_its_screen_is_gone() {
    let mut ap = Autopilot::new("g");
    ap.observe(7, 0);
    ap.handed = Some(7);
    ap.observe(7, 1_000);
    assert_eq!(ap.handed, Some(7), "still the same dialog");
    ap.observe(8, 2_000);
    assert_eq!(ap.handed, None, "the screen moved on: ask again next time");
}

#[test]
fn started_decisions_are_capped_too() {
    let mut ap = Autopilot::new("g");
    for n in 0..MAX_STARTED_PER_HOUR as u64 {
        assert_eq!(ap.limit(n, 0), None);
        ap.started(0);
    }
    assert!(
        ap.limit(999, 0).is_some(),
        "a jittery screen restarts decisions without end"
    );
}

#[test]
fn a_new_turn_counts_repeats_afresh() {
    let mut ap = Autopilot::new("g");
    for _ in 0..MAX_REPEATS {
        ap.answered(7, 0, String::new());
    }
    assert!(ap.limit(7, 0).is_some());
    ap.new_turn(7);
    assert_eq!(
        ap.limit(7, 0),
        None,
        "the fourth `cargo test` of a new turn is no loop"
    );
}

#[test]
fn stillness_is_measured_from_the_last_change() {
    let mut ap = Autopilot::new("g");
    assert_eq!(ap.observe(1, 10_000), 0);
    assert_eq!(ap.observe(1, 13_000), 3_000);
    assert_eq!(ap.observe(2, 14_000), 0);
}
