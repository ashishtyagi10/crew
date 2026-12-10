//! The ribbon: the turn's runs in order on a time axis, the open one
//! flowing, never full while the turn runs.
use super::*;

const W: u16 = 40;

fn canvas() -> Canvas {
    Canvas::with_sub(W, 1, 2.0, 4)
}

fn frame(level: MotionLevel, now: u64, stalled: bool) -> Frame {
    Frame {
        w: f32::from(W),
        elapsed: 7_500,
        span: 15_000.0,
        runs: vec![(Kind::Think, 0, 3_000), (Kind::Read, 3_000, 7_500)],
        lit: if stalled { 0.0 } else { 1.0 },
        stalled,
        pulse: 0.0,
        level,
        now,
    }
}

/// The pixel at column `x`, mid row.
fn at(c: &Canvas, x: f32) -> crate::plot::canvas::Px {
    let (ix, iy) = ((x * c.scale) as usize, c.h / 2);
    c.px[iy * c.w + ix]
}

#[test]
fn runs_land_where_they_fell_and_the_rest_is_track() {
    let _g = crate::app::theme_test_guard();
    let mut c = canvas();
    ribbon(&mut c, &frame(MotionLevel::Off, 0, false));
    // 7.5 s of a 15 s axis on 40 columns: the head at 20.
    assert!(at(&c, 4.0).a > 0.9 && at(&c, 15.0).a > 0.9);
    assert!(at(&c, 30.0).a < 0.9, "past the head is the track alone");
    // Think (0..8) and read (8..20) in their own colours.
    let rgb = |p: crate::plot::canvas::Px| p.resolve().0;
    assert_ne!(rgb(at(&c, 4.0)), rgb(at(&c, 15.0)));
}

#[test]
fn off_is_a_still_picture_and_full_flows_only_the_open_run() {
    let _g = crate::app::theme_test_guard();
    let draw = |level, now| {
        let mut c = canvas();
        ribbon(&mut c, &frame(level, now, false));
        c
    };
    let (a, b) = (draw(MotionLevel::Off, 100), draw(MotionLevel::Off, 400));
    assert!(a.px == b.px, "Off: nothing moves");
    let (a, b) = (draw(MotionLevel::Full, 100), draw(MotionLevel::Full, 400));
    assert!(at(&a, 4.0) == at(&b, 4.0), "a closed run holds still");
    // The open run is columns 8..20.
    let moved = (0..44).any(|i| {
        let x = 8.2 + i as f32 * 0.25;
        at(&a, x) != at(&b, x)
    });
    assert!(moved, "the open run's light flows");
}

#[test]
fn a_stall_stills_and_dims_the_bar() {
    let _g = crate::app::theme_test_guard();
    let draw = |now, stalled| {
        let mut c = canvas();
        ribbon(&mut c, &frame(MotionLevel::Full, now, stalled));
        c
    };
    assert!(draw(100, true).px == draw(400, true).px);
    assert!(at(&draw(100, true), 4.0).a < at(&draw(100, false), 4.0).a);
}

#[test]
fn the_bar_wants_its_row_exactly_while_the_code_line_has_one() {
    let mut p = crate::chat::tests::pane();
    assert_eq!(rows(&p, 60), 0);
    p.awaiting = true;
    assert_eq!(rows(&p, 60), 1);
    assert_eq!(rows(&p, crate::chatcodeline::MIN_COLS - 1), 0);
}
