//! What the activity bar marks beside its icons: the badges, and which sections' places are
//! on screen.
//!
//! The bar's `▎` stripe says which PANEL is open. It said nothing about the right side: with the
//! panel on Panes and Far's pane tiled beside your shells, the Far icon looked like any other.
//! Now an icon whose place ([`crate::navdrive::place_of`]) is visible wears a dot under it, so
//! the bar answers "is it already up?" before you click.
use crate::app::CrewApp;
use crate::navsection::NavSection;

/// The bit section `s` takes in a [`crate::navbar::Badges::shown`] mask.
pub(crate) fn bit(s: NavSection) -> u8 {
    let i = NavSection::ALL.iter().position(|&n| n == s).unwrap_or(0);
    1 << i
}

/// The on-screen dot under an icon centred on `at` (half-size `u`) in row `row`: `(x, y,
/// radius)`, halfway between the icon's foot and the foot of its slot (its row and the row of
/// air under it), so it never touches the icon or the next one.
pub(crate) fn dot(at: (f32, f32), u: f32, row: f32, aspect: f32) -> (f32, f32, f32) {
    let foot = (row - 0.5 + 2.0) * aspect;
    let y = 0.5 * (at.1 + u + foot);
    (at.0, y, (0.18 * u).min(0.4 * (foot - at.1 - u)))
}

/// Draw [`dot`] on the bar's canvas, in `ink`.
pub(crate) fn paint_dot(
    c: &mut crate::plot::Canvas,
    at: (f32, f32),
    u: f32,
    row: f32,
    aspect: f32,
    ink: (u8, u8, u8),
) {
    let (x, y, r) = dot(at, u, row, aspect);
    let bbox = (x - r - 0.2, y - r - 0.2, 2.0 * r + 0.4, 2.0 * r + 0.4);
    c.fill_sdf(bbox, ink, 1.0, |px, py| {
        crate::plot::sdf::disc((px, py), (x, y), r)
    });
}

impl CrewApp {
    /// The badges the bar carries this frame.
    pub(crate) fn nav_badges(&self, rows: &[crate::panelist::PaneRow]) -> crate::navbar::Badges {
        let spin = crate::update::spinner_frame(crate::anim::now_ms());
        crate::navbar::Badges {
            panes: crate::navbar::panes_badge(rows, spin),
            unread: crate::inboxglance::unread_count(),
            shown: self.places_shown(),
            // What waits on YOU: a stopped prompt or a plan. Tasks in flight are not, and
            // the card's "all quiet" row is not anything.
            waiting: self.glance().map_or(0, |g| {
                use crate::navglance::Wait;
                g.waiting
                    .iter()
                    .filter(|w| matches!(w.kind, Wait::Blocked | Wait::Plan))
                    .count()
            }),
        }
    }

    /// The sections whose place is on screen now: the zoomed pane while one is (it covers the
    /// rest), else the tiles on the grid — not a pane that zooms when focused (Far, Inbox, a
    /// viewer) while it is not, which is drawn nowhere. Panes has no place: the stripe already
    /// says the grid.
    pub(crate) fn places_shown(&self) -> u8 {
        let zoom = self.zoomed_pane();
        let visible = |i: usize| match zoom {
            Some(z) => z == i,
            None => self.on_grid(i),
        };
        NavSection::ALL
            .into_iter()
            .filter_map(|s| crate::navdrive::place_of(s).map(|pl| (s, pl)))
            .filter(|&(_, pl)| {
                (0..self.panes.len()).any(|i| visible(i) && pl.holds(&self.panes[i]))
            })
            .fold(0, |m, (s, _)| m | bit(s))
    }
}

#[cfg(test)]
#[path = "navshown_tests.rs"]
mod tests;
