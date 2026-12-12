//! A bell pulses the card it rang in.
//!
//! A bell used to say itself only on panes you were NOT looking at: a `!` on
//! the border and a nav marker, both for unfocused panes, plus a toast. While
//! crew had your eyes, the card that rang did nothing, so the toast was the
//! only sign of WHICH card it was. Now every card that rings — focused or not —
//! lights its frame toward the theme's bell colour in two short beats.
//!
//! Kept off `Pane` (keyed by its lasting `uid`), because a pulse is a few
//! hundred milliseconds of chrome and every pane literal in the tests would
//! otherwise grow a field. Entries expire on their own once the pulse is over.
use std::cell::RefCell;

/// The whole pulse: two beats of `RING_MS / 2` each.
pub(crate) const RING_MS: u64 = 600;
/// At most one pulse per pane per this long, so a program spamming BEL (a
/// `tail` over a log full of `\a`) cannot strobe the frame.
pub(crate) const GAP_MS: u64 = 1000;

thread_local! {
    /// `(pane uid, when its pulse began)`.
    static RINGS: RefCell<Vec<(u32, u64)>> = const { RefCell::new(Vec::new()) };
}

/// The pane `uid` rang at `now`: start its pulse, unless one began less than
/// `GAP_MS` ago. With Motion off nothing is started — the `!` and the toast
/// still say it, and a flashing frame is exactly what reduce motion asks not
/// to see.
pub(crate) fn ring(uid: u32, now: u64) {
    if crate::attention::steady() {
        return;
    }
    RINGS.with_borrow_mut(|v| {
        v.retain(|&(_, at)| now.saturating_sub(at) < GAP_MS);
        if !v.iter().any(|&(u, _)| u == uid) {
            v.push((uid, now));
        }
    });
}

/// How far pane `uid`'s frame is lit at `now`, `0.0..=1.0`: two beats of
/// `sin²`, so it starts and ends at exactly nothing and never pops.
pub(crate) fn level(uid: u32, now: u64) -> f32 {
    let at = RINGS.with_borrow(|v| v.iter().find(|&&(u, _)| u == uid).map(|&(_, at)| at));
    at.map_or(0.0, |at| curve(now.saturating_sub(at)))
}

/// Run `glow` — the theme's own treatment of the frame (the modern gradient ring, the CRT
/// trace) — then light the frame toward the bell colour by `b.ring`. After, not before: a ring
/// recolours only cells still wearing the plain stroke, so a frame lit first would lose its
/// gradient for the length of the pulse and pop back at the end. A broadcast frame is not lit:
/// it says where your keys go.
pub(crate) fn lit(
    v: &mut [crew_render::CellView],
    b: &crate::panecard::Bar,
    glow: impl FnOnce(&mut [crew_render::CellView]),
) {
    let stroke = crate::panecardink::stroke(b, (0, 0, 0)).0;
    let frame: Vec<usize> = match b.ring > 0.0 && !b.broadcast {
        true => (0..v.len())
            .filter(|&i| v[i].fg == stroke && crate::panecard::is_frame_glyph(v[i].c))
            .collect(),
        false => Vec::new(),
    };
    glow(v);
    let bell = crew_theme::theme().bell;
    for i in frame {
        v[i].fg = crate::anim::lerp_rgb(v[i].fg, bell, b.ring);
    }
}

/// The pulse's shape, `dt` ms after it began.
pub(crate) fn curve(dt: u64) -> f32 {
    if dt >= RING_MS {
        return 0.0;
    }
    let beat = (RING_MS / 2) as f32;
    (std::f32::consts::PI * dt as f32 / beat).sin().powi(2)
}

/// True while any pulse is still running: the frame loop keeps drawing only
/// then, so a rung bell costs `RING_MS` of frames and nothing after.
pub(crate) fn any(now: u64) -> bool {
    RINGS.with_borrow(|v| v.iter().any(|&(_, at)| now.saturating_sub(at) < RING_MS))
}

#[cfg(test)]
#[path = "bellring_tests.rs"]
mod tests;
