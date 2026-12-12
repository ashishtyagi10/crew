use super::*;
use crate::motion::{set_level, MotionLevel};

#[test]
fn the_pulse_starts_and_ends_dark_and_beats_twice() {
    assert_eq!(curve(0), 0.0, "no pop on the first frame");
    assert!(curve(RING_MS / 4) > 0.99, "first beat peaks");
    assert!(curve(RING_MS / 2) < 0.01, "dark between the beats");
    assert!(curve(RING_MS * 3 / 4) > 0.99, "second beat peaks");
    assert_eq!(curve(RING_MS), 0.0, "over at RING_MS");
    assert_eq!(curve(RING_MS * 10), 0.0);
}

#[test]
fn a_ring_lights_only_its_own_pane_and_then_lets_go() {
    let _g = crate::app::motion_test_guard();
    set_level(MotionLevel::Full);
    ring(7, 10_000);
    assert!(level(7, 10_000 + RING_MS / 4) > 0.99);
    assert_eq!(
        level(8, 10_000 + RING_MS / 4),
        0.0,
        "another pane stays dark"
    );
    assert!(any(10_000 + 1));
    assert!(!any(10_000 + RING_MS), "no frames owed once it is over");
}

#[test]
fn a_bell_storm_pulses_once_per_gap() {
    let _g = crate::app::motion_test_guard();
    set_level(MotionLevel::Full);
    ring(3, 50_000);
    // Rung again mid-pulse: the pulse is not restarted (it would never end
    // under a steady stream of BEL).
    ring(3, 50_000 + RING_MS / 2);
    assert!(
        level(3, 50_000 + RING_MS * 3 / 4) > 0.99,
        "still the first pulse"
    );
    ring(3, 50_000 + GAP_MS - 1);
    assert_eq!(
        level(3, 50_000 + GAP_MS - 1 + RING_MS / 4),
        0.0,
        "inside the gap: ignored"
    );
    ring(3, 50_000 + GAP_MS);
    assert!(
        level(3, 50_000 + GAP_MS + RING_MS / 4) > 0.99,
        "after the gap: a new pulse"
    );
}

#[test]
fn motion_off_never_flashes() {
    let _g = crate::app::motion_test_guard();
    set_level(MotionLevel::Off);
    ring(11, 90_000);
    assert_eq!(level(11, 90_000 + RING_MS / 4), 0.0);
    assert!(!any(90_000 + 1));
    set_level(MotionLevel::Full);
}

/// On a modern theme the focused frame is a gradient ring. Lit at the peak it is the bell
/// colour all round; half lit it is still a gradient (the ring was drawn first, then lit), and
/// at rest it is the ring exactly. A broadcast frame is never lit.
#[test]
fn a_ringing_frame_is_lit_over_the_theme_ring_not_instead_of_it() {
    let _g = crate::app::theme_test_guard();
    crew_theme::set_theme(crew_theme::ThemeId::Nebula);
    let bell = crew_theme::theme().bell;
    let card = |ring: f32, broadcast: bool| {
        let b = crate::panecard::Bar {
            title: "zsh",
            focused: true,
            broadcast,
            ring,
            focus_t: 1.0,
            assemble_t: 1.0,
            ..Default::default()
        };
        let mut v = crate::panecard::pane_card(38, 10, &b);
        lit(&mut v, &b, |v| {
            crate::modernring::ring(v, 40, 12, false, 1.0, 0)
        });
        v
    };
    let frame = |v: &[crew_render::CellView]| -> Vec<(u8, u8, u8)> {
        v.iter()
            .filter(|c| c.row == 11 && crate::panecard::is_frame_glyph(c.c))
            .map(|c| c.fg)
            .collect()
    };
    let rest = frame(&card(0.0, false));
    assert!(
        rest.windows(2).any(|w| w[0] != w[1]),
        "the ring is a gradient"
    );
    assert!(frame(&card(1.0, false)).iter().all(|&c| c == bell), "peak");
    let half = frame(&card(0.5, false));
    assert!(
        half.windows(2).any(|w| w[0] != w[1]),
        "half lit, still a gradient"
    );
    assert!(half.iter().all(|&c| c != bell));
    assert_eq!(
        frame(&card(1.0, true)),
        frame(&card(0.0, true)),
        "broadcast"
    );
}
