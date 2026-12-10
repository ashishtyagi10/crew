//! The stepper: a pill a step, the done ones filled, a finished step
//! sweeping in.
use super::*;
use crate::motion::set_level;

fn step(state: StepState) -> Step {
    Step {
        text: "s".into(),
        state,
    }
}

fn plan(done: usize, n: usize) -> Vec<Step> {
    (0..n)
        .map(|i| match i {
            i if i < done => step(StepState::Done),
            i if i == done => step(StepState::Active),
            _ => step(StepState::Pending),
        })
        .collect()
}

#[test]
fn the_first_sight_of_a_plan_is_settled() {
    let _g = crate::app::theme_test_guard();
    set_level(MotionLevel::Full);
    let lane = Lane::start(0);
    let s = Steps::of(&plan(1, 3), &lane, 1_000);
    assert_eq!((s.n, s.active, s.sweeping), (3, Some(1), false));
    assert!((s.frac - 1.0 / 3.0).abs() < 1e-6);
}

#[test]
fn a_finished_step_sweeps_in_rather_than_appearing() {
    let _g = crate::app::theme_test_guard();
    set_level(MotionLevel::Full);
    let lane = Lane::start(0);
    Steps::of(&plan(1, 3), &lane, 1_000);
    // The change is seen at 1.1 s, and the sweep is under way 150 ms on.
    Steps::of(&plan(2, 3), &lane, 1_100);
    let mid = Steps::of(&plan(2, 3), &lane, 1_250);
    assert!(mid.sweeping);
    assert!(mid.frac > 1.0 / 3.0 && mid.frac < 2.0 / 3.0, "{}", mid.frac);
    let after = Steps::of(&plan(2, 3), &lane, 1_000 + 2_000);
    assert!(!after.sweeping && (after.frac - 2.0 / 3.0).abs() < 1e-6);
}

/// Alpha at column `x`, mid row, of a stepper drawn at `now`.
fn draw_at(s: &Steps, level: MotionLevel, now: u64) -> Canvas {
    let mut c = Canvas::with_sub(30, 1, 2.0, 4);
    draw(&mut c, 30.0, s, (200, 100, 50), false, level, now);
    c
}

fn alpha(c: &Canvas, x: f32) -> f32 {
    c.px[(c.h / 2) * c.w + (x * c.scale) as usize].a
}

#[test]
fn done_steps_are_solid_the_active_one_breathes_and_the_rest_is_track() {
    let _g = crate::app::theme_test_guard();
    let s = Steps {
        n: 3,
        frac: 1.0 / 3.0,
        sweeping: false,
        active: Some(1),
    };
    let a = draw_at(&s, MotionLevel::Full, 0);
    let b = draw_at(&s, MotionLevel::Full, 800);
    // Three pills of ~9.7 columns, 0.4 apart.
    assert!(alpha(&a, 5.0) > 0.9, "the done step");
    assert!(
        alpha(&a, 15.0) != alpha(&b, 15.0),
        "the active one breathes"
    );
    assert!(
        alpha(&a, 25.0) == alpha(&b, 25.0),
        "a pending step holds still"
    );
    assert!(alpha(&a, 25.0) < 0.9);
    // A gap between two steps' pills.
    let gap = 30.0 / 3.0 - 0.4 / 3.0 + 0.15;
    assert!(alpha(&a, gap) < alpha(&a, 5.0));
}

#[test]
fn a_long_plan_is_one_pill_that_is_never_full_until_done() {
    let _g = crate::app::theme_test_guard();
    let s = Steps {
        n: 40,
        frac: 39.0 / 40.0,
        sweeping: false,
        active: Some(39),
    };
    let c = draw_at(&s, MotionLevel::Off, 0);
    assert!(alpha(&c, 10.0) > 0.9 && alpha(&c, 28.0) > 0.9);
    let near_end = alpha(&c, 29.6);
    assert!(near_end < 0.95, "the last step is not done: {near_end}");
}
