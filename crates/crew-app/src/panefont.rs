//! A pane whose text is set at its own size (`/font pane <n>`).
//!
//! The window has one cell, and the card's frame, its legend, its buttons
//! and the gutter all stay in it, so a card never moves or changes shape.
//! Only what is INSIDE the frame is measured in the pane's own cell: its
//! grid (and so the pty's size), where its content starts, and which cell a
//! click lands on. A shell only for now: other panes draw charts sized to
//! the window's cell (`plot::device`). Not kept across a restart.
use crate::app::CrewApp;
use crate::pane::{Pane, PaneContent};
use crew_render::TextSize;
use std::cell::RefCell;
use std::collections::HashMap;

/// What one pane asked for and what it came to this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Own {
    /// The size asked for, in points (the config's unit).
    pub pt: f32,
    /// `pt` measured for this window ([`resolve`]); `None` until then.
    pub size: Option<TextSize>,
    /// The frame's inner cells in the WINDOW's cell, `(cols, rows)`, as
    /// [`fit`] last placed it: the card is drawn this big, whatever its grid.
    pub frame: (u16, u16),
}

thread_local! {
    /// By pane uid, which no other pane ever gets (`paneaddr`).
    static OWN: RefCell<HashMap<u32, Own>> = RefCell::new(HashMap::new());
}

fn get(uid: u32) -> Option<Own> {
    OWN.with(|o| o.borrow().get(&uid).copied())
}

fn with(uid: u32, f: impl FnOnce(&mut Own)) {
    OWN.with(|o| o.borrow_mut().get_mut(&uid).map(f));
}

/// Give pane `uid` text of `pt` points, or the window's again (`None`).
pub(crate) fn set(uid: u32, pt: Option<f32>) {
    OWN.with(|o| match pt {
        Some(pt) => {
            let own = Own {
                pt,
                size: None,
                frame: (0, 0),
            };
            o.borrow_mut().insert(uid, own);
        }
        None => {
            o.borrow_mut().remove(&uid);
        }
    });
}

/// The size pane `p` asked for, in points.
pub(crate) fn pt(p: &Pane) -> Option<f32> {
    get(p.uid).map(|o| o.pt)
}

/// Pane `p`'s own text size, as measured for this frame.
pub(crate) fn size(p: &Pane) -> Option<TextSize> {
    get(p.uid).and_then(|o| o.size)
}

/// The cell pane `p`'s content is measured in: its own, or the window's.
pub(crate) fn cell(p: &Pane, cw: f32, ch: f32) -> (f32, f32) {
    size(p).map_or((cw, ch), |t| t.cell)
}

/// The frame's inner cells, `(cols, rows)`, when they are not the grid's.
pub(crate) fn frame(p: &Pane) -> Option<(u16, u16)> {
    size(p)
        .and(get(p.uid))
        .map(|o| o.frame)
        .filter(|&f| f != (0, 0))
}

/// Measure every pane's size for this frame: `measure` turns physical px
/// into a size (`Renderer::text_size`), `scale` points into px.
pub(crate) fn resolve(panes: &[Pane], scale: f32, measure: impl Fn(f32) -> TextSize) {
    for p in panes {
        with(p.uid, |o| o.size = Some(measure(o.pt * scale)));
    }
}

/// The grid of a pane in a card whose frame holds `inner` window cells:
/// as many of its own cells as fit in the same px (exactly `inner` when the
/// cells agree). Records the frame for [`frame`].
pub(crate) fn fit(p: &Pane, inner: (u16, u16), win: (f32, f32), own: (f32, f32)) -> (u16, u16) {
    with(p.uid, |o| o.frame = inner);
    let fit = |n: u16, w: f32, o: f32| ((f32::from(n) * w / o).floor() as u16).max(1);
    (fit(inner.0, win.0, own.0), fit(inner.1, win.1, own.1))
}

impl CrewApp {
    /// `/font pane [<n>|reset]`: set the focused shell's text size, or give
    /// it the window's again.
    pub(crate) fn pane_font_cmd(&mut self, arg: &str) {
        let Some(p) = self.panes.get(self.focused) else {
            return;
        };
        let uid = p.uid;
        let arg = arg.trim();
        if !matches!(p.content, PaneContent::Terminal(_)) {
            return self.set_status("/font pane: only a shell pane has a size of its own");
        }
        if arg.is_empty() {
            let now = pt(p).map_or("the window's".into(), |n| format!("{n}"));
            return self.set_status(format!("pane font size {now} — /font pane <n> or reset"));
        }
        if arg.eq_ignore_ascii_case("reset") {
            set(uid, None);
            self.redraw();
            return self.set_status("pane font size: the window's");
        }
        match arg.parse::<f32>() {
            Ok(n) if n.is_finite() => {
                // The window's own bounds (`configclamp`).
                let n = n.clamp(12.0, 32.0);
                set(uid, Some(n));
                self.redraw();
                self.set_status(format!("pane font size {n}"));
            }
            _ => self.set_status(format!("font pane: not a number: {arg}")),
        }
    }
}

#[cfg(all(test, unix))]
#[path = "panefont_tests.rs"]
mod tests;

#[cfg(all(test, unix))]
#[path = "panefontmarks_tests.rs"]
mod marks_tests;

#[cfg(all(test, unix))]
#[path = "panefontshot_tests.rs"]
mod shot_tests;
