//! The turn bar: a drawn pill under the code line, saying how the turn is
//! going while it runs.
//!
//! The code line says THAT smith is working (a word decoding, a streak, the
//! clock) and the card's border comet says it is busy. Neither says how far
//! along it is or where the time is going. This bar does, in one of two
//! forms, from what the pane actually knows:
//!
//! - **The agent keeps a plan** (`pane.checklist`): a stepper, one pill a
//!   step. Done steps are solid in the accent, the one the agent is on
//!   breathes in its phase's colour, and a finished step fills by sweeping in
//!   rather than appearing (`chatturnsteps`). Real progress, real count.
//! - **No plan:** the turn's own timeline (`chatlane`). Think, read, edit and
//!   run in the receipt strip's colours, laid out where they fell on a time
//!   axis that steps up as the turn goes on. A light flows through the run
//!   that's open now, and its head glows brighter as tokens arrive.
//!
//! The bar moves only while work does, like the code line: a stall dims it
//! and stills its light. At Motion Off it is a still picture of the same
//! information. It claims a row of its own (granted with the code line's,
//! `chatchecklist::rows`), and a short pane gives it up before the plan's
//! steps and the line.
use crew_render::Paint;

use crate::chat::ChatPane;
use crate::chatlane::span_ms;
use crate::chatstrip::Kind;
use crate::motion::MotionLevel;
use crate::plot::{sdf, Canvas};
use crate::shimmer::Color;

/// Left inset, the code line's.
pub(crate) const INSET: u16 = 1;
/// The pill's height in its row: over a meter's 0.30, or four colours blur.
pub(crate) const HEIGHT: f32 = 0.38;
/// The flowing light: one wavelength (columns) crossed per `FLOW_MS`.
const FLOW_MS: u64 = 900;
const WAVE: f32 = 2.5;

/// One frame of the ribbon, so a test can stand anywhere in a turn.
pub(crate) struct Frame {
    /// The bar's width, in columns.
    pub w: f32,
    /// Ms since the turn began.
    pub elapsed: u64,
    /// The axis span on show (swept), in ms.
    pub span: f64,
    /// `(kind, from, to)` in ms since the turn began.
    pub runs: Vec<(Kind, u64, u64)>,
    /// How lively the turn is (1 on a fresh event), and whether it stalled.
    pub lit: f32,
    pub stalled: bool,
    /// Token pulse, 0..1.
    pub pulse: f32,
    pub level: MotionLevel,
    pub now: u64,
}

/// Rows the bar wants: one whenever the code line has its row.
pub(crate) fn rows(pane: &ChatPane, cols: u16) -> u16 {
    crate::chatcodeline::code_rows(pane, cols)
}

/// The bar painted at `row`, `(cols - 2)` columns wide from [`INSET`].
pub(crate) fn art(pane: &ChatPane, cols: u16, row: u16, now: u64, aspect: f32) -> Vec<Paint> {
    if rows(pane, cols) == 0 {
        return Vec::new();
    }
    let w = cols.saturating_sub(INSET + 1);
    let mut c = Canvas::new(w, 1, aspect);
    let (since, last_work) = pane.work_clock(now);
    let quiet = now.saturating_sub(last_work);
    let level = crate::motion::level();
    let stalled = quiet > crate::chatcodeline::STALL_MS && !pane.tools_running();
    let lit = 1.0 - (quiet as f32 / crate::chatcodeline::STALL_MS as f32).min(1.0);
    let pulse = pane
        .token_pulse
        .values()
        .map(|&t| crate::shimmer::pulse_mix(Some(t), now, level))
        .fold(0.0, f32::max);
    let lane = &pane.watch.lane;
    let elapsed = now.saturating_sub(since);
    if pane.checklist.is_empty() {
        let f = Frame {
            w: f32::from(w),
            elapsed,
            span: lane.span.tick(span_ms(elapsed) as f64, now),
            runs: lane.runs_at(now),
            lit,
            stalled,
            pulse,
            level,
            now,
        };
        ribbon(&mut c, &f);
    } else {
        let steps = crate::chatturnsteps::Steps::of(&pane.checklist, lane, now);
        let phase = phase_ink(lane.current().unwrap_or(Kind::Think));
        crate::chatturnsteps::draw(&mut c, f32::from(w), &steps, phase, stalled, level, now);
    }
    c.paint()
        .into_iter()
        .map(|p| p.shifted(f32::from(INSET), f32::from(row)))
        .collect()
}

/// A phase's colour, the receipt strip's, floored against the page.
pub(crate) fn phase_ink(k: Kind) -> Color {
    let page = crew_theme::theme().page_bg;
    crew_theme::readable::against(
        crate::chatreceiptstrip::ink(k),
        page,
        crew_theme::readable::MARK_FLOOR,
    )
}

/// The pill's box in a canvas one row tall: `(top, height)`.
pub(crate) fn band(c: &Canvas) -> (f32, f32) {
    let row_h = c.row_units();
    let h = row_h * HEIGHT;
    ((row_h - h) * 0.5, h)
}

/// The flowing light's lift at `x` (0..1): a travelling cosine, or nothing
/// at Off or in a stall.
pub(crate) fn flow(x: f32, now: u64, level: MotionLevel, stalled: bool) -> f32 {
    let p = crate::shimmer::period(FLOW_MS, level);
    if p == 0 || stalled {
        return 0.0;
    }
    let t = (now % p) as f32 / p as f32;
    let phase = (x / WAVE - t) * std::f32::consts::TAU;
    0.5 * (1.0 + phase.cos())
}

/// The time ribbon: the axis's track, the runs in their colours, the open
/// run flowing, and the head's glow.
pub(crate) fn ribbon(c: &mut Canvas, f: &Frame) {
    let (top, h) = band(c);
    let track = crate::summarymeter::meter_track();
    let r = h * 0.5;
    let w = f.w;
    c.fill_sdf(
        (0.0, top, w, h),
        track,
        crate::plot::meter::track_alpha(),
        |px, py| sdf::round_box((px, py), 0.0, top, w, h, r),
    );
    let x_of = |ms: u64| (ms as f64 / f.span.max(1.0)) as f32 * w;
    let head = x_of(f.elapsed).clamp(0.0, w);
    if head <= 0.0 {
        return;
    }
    let ink = crew_theme::theme().ink;
    let fade = if f.stalled { 0.5 } else { 0.95 };
    let open = f.runs.last().map_or(0.0, |r| x_of(r.1));
    let fill_w = head.max(h.min(w));
    let runs: Vec<(f32, Color)> = f
        .runs
        .iter()
        .map(|&(k, from, _)| (x_of(from), phase_ink(k)))
        .collect();
    let cur = runs.last().map_or(ink, |r| r.1);
    let (level, now, stalled) = (f.level, f.now, f.stalled);
    c.fill_sdf_shaded(
        (0.0, top, fill_w, h),
        move |px, py| sdf::round_box((px, py), 0.0, top, fill_w, h, r),
        move |px, _| {
            let col = runs
                .iter()
                .rev()
                .find(|(x, _)| px >= *x)
                .map_or(runs.first().map_or(ink, |r| r.1), |r| r.1);
            let lift = if px >= open {
                0.28 * flow(px, now, level, stalled)
            } else {
                0.0
            };
            (crate::anim::lerp_rgb(col, ink, lift), fade)
        },
    );
    // The head: a soft dot at the leading edge, lit by the turn's last sign
    // of work and brighter on each burst of tokens.
    let glow = (0.45 * f.lit + 0.55 * f.pulse).min(1.0);
    if f.level == MotionLevel::Off || f.stalled || glow <= 0.02 {
        return;
    }
    let col = crate::anim::lerp_rgb(cur, ink, 0.3 + 0.5 * f.pulse);
    let (cx, cy, rad) = (head - r * 0.6, top + r, r * (1.25 + 0.35 * f.pulse));
    c.fill_sdf(
        (cx - rad, cy - rad, rad * 2.0, rad * 2.0),
        col,
        0.25 + 0.65 * glow,
        move |px, py| sdf::disc((px, py), (cx, cy), rad),
    );
}

#[cfg(test)]
#[path = "chatturnbar_tests.rs"]
mod tests;
