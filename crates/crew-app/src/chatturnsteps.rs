//! The turn bar's stepper: the agent's plan as one pill a step.
//!
//! The plan rows over the code line (`chatchecklist`) say WHICH steps are
//! done; this says how far along the plan is at a glance, as a bar. Done
//! steps are solid in the accent. The step the agent is on breathes in the
//! colour of the phase it is in, with the bar's light flowing through it. A
//! step that finishes fills by sweeping in on the readout clock
//! (`readout::Counter`, as the swarm's bar does), and the cell its front is
//! crossing glows toward the page ink while it moves.
//!
//! A plan too long for a pill a step (under [`MIN_STEP`] columns each) is
//! drawn as one pill, filled to the done fraction, with the agent's step
//! breathing beyond the fill. The fill never reaches the end before every
//! step is done.
use crew_hive::tools::todowire::{Step, StepState};

use crate::chatlane::Lane;
use crate::motion::MotionLevel;
use crate::plot::{sdf, Canvas};
use crate::shimmer::Color;

/// Narrowest pill a step gets before the stepper goes continuous.
const MIN_STEP: f32 = 1.6;
/// The gap between two steps' pills, in columns.
const GAP: f32 = 0.4;
/// One breath of the step the agent is on.
const BREATH_MS: u64 = 1_600;

/// What the stepper draws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Steps {
    pub n: usize,
    /// The done fraction on show (swept), and whether it is still sweeping.
    pub frac: f32,
    pub sweeping: bool,
    /// The step the agent is on, if any.
    pub active: Option<usize>,
}

impl Steps {
    pub(crate) fn of(steps: &[Step], lane: &Lane, now: u64) -> Self {
        let n = steps.len();
        let done = steps.iter().filter(|s| s.state == StepState::Done).count();
        let frac = lane.fill.tick(done as f64 / n.max(1) as f64, now) as f32;
        Self {
            n,
            frac,
            sweeping: lane.fill.live(now),
            active: steps.iter().position(|s| s.state == StepState::Active),
        }
    }
}

/// The breath of the step the agent is on: 0.35..1, still (0.7) at Off and
/// dim in a stall.
fn breath(now: u64, level: MotionLevel, stalled: bool) -> f32 {
    let p = crate::shimmer::period(BREATH_MS, level);
    match (p, stalled) {
        (_, true) => 0.3,
        (0, _) => 0.7,
        _ => {
            let t = (now % p) as f32 / p as f32;
            0.35 + 0.65 * 0.5 * (1.0 - (t * std::f32::consts::TAU).cos())
        }
    }
}

/// Draw `s` across a `w`-column canvas. `phase` is the colour of the phase
/// the agent is in.
pub(crate) fn draw(
    c: &mut Canvas,
    w: f32,
    s: &Steps,
    phase: Color,
    stalled: bool,
    level: MotionLevel,
    now: u64,
) {
    let (top, h) = crate::chatturnbar::band(c);
    let r = h * 0.5;
    let t = crew_theme::theme();
    let (ink, page) = (t.ink, t.page_bg);
    let track = crate::summarymeter::meter_track();
    let accent = crate::palette::accent();
    let n = s.n.max(1) as f32;
    let discrete = (w - GAP * (n - 1.0)) / n >= MIN_STEP;
    let (count, seg_w, gap) = match discrete {
        true => (s.n.max(1), (w - GAP * (n - 1.0)) / n, GAP),
        false => (1, w, 0.0),
    };
    let breathe = breath(now, level, stalled);
    let mut pill = |x: f32, pw: f32, col: Color, alpha: f32, lift: f32| {
        if pw <= 0.0 {
            return;
        }
        let pw = pw.max(h.min(seg_w));
        c.fill_sdf_shaded(
            (x, top, pw, h),
            move |px, py| sdf::round_box((px, py), x, top, pw, h, r),
            move |px, _| {
                let l = lift * crate::chatturnbar::flow(px, now, level, stalled);
                (crate::anim::lerp_rgb(col, ink, l), alpha)
            },
        );
    };
    for i in 0..count {
        let x = i as f32 * (seg_w + gap);
        pill(x, seg_w, track, crate::plot::meter::track_alpha(), 0.0);
        // How much of this pill the done fraction covers.
        let amt = match discrete {
            true => (s.frac * n - i as f32).clamp(0.0, 1.0),
            false => s.frac,
        };
        // The step the agent is on, breathing in its phase's colour.
        if let Some(a) = s.active {
            let (ax, aw) = match discrete {
                true if a == i && amt < 1.0 => (x, seg_w),
                false => (w * a as f32 / n, w / n),
                _ => (0.0, 0.0),
            };
            pill(ax, aw, phase, 0.25 + 0.55 * breathe, 0.3);
        }
        if amt > 0.0 {
            // The front of a sweep glows toward the ink as it crosses.
            let glow = match s.sweeping && amt < 1.0 {
                true => 0.45,
                false => 0.0,
            };
            let col = crate::anim::lerp_rgb(accent, ink, glow);
            let col = crew_theme::readable::against(col, page, crew_theme::readable::MARK_FLOOR);
            pill(x, seg_w * amt, col, 0.95, 0.0);
        }
    }
}

#[cfg(test)]
#[path = "chatturnsteps_tests.rs"]
mod tests;
