//! Where a composer pop-up sits, and how wide it is. The "commands" palette,
//! the attach picker, the model picker, the key prompt, Cmd+F and Ctrl+R all
//! stand ABOVE the focused crew pane's composer, flush with its left edge —
//! a menu growing out of the prompt, the shape every dropdown has taught.
//!
//! The composer is not the pane's last rows: `chatplace::grants` puts the
//! summary footer (model · cost · mode line, up to three rows) under it.
//! Every pop-up used to subtract the composer alone, so it landed on the
//! composer itself and hid the very text being chosen. And every pop-up
//! used to be as wide as the pane, its list centred in a band of nothing:
//! on a full-window pane, a five-row picker was a box the width of the
//! screen with forty characters in the middle. One function, one source of
//! the composer's top (the same grants the pane is drawn from); one width
//! rule, the card's own measure.
use crate::chat::ChatPane;
use crate::layout::Rect;
use crew_render::{CellView, PaneScene};

/// A composer pop-up as its builder hands it over: the card's cells, laid
/// out in `cols` × `rows`. `scene` turns it into the overlay on the pane.
pub(crate) struct Popup {
    pub cells: Vec<CellView>,
    pub cols: u16,
    pub rows: u16,
}

/// A card is never narrower than this: a one-word list is still a card,
/// with room for its legend and the hint on its bottom edge.
pub(crate) const MIN_COLS: u16 = 36;

/// The card's width in cells for `content` columns of rows inside a pane
/// `cols` wide: the content plus its two border columns, floored at
/// [`MIN_COLS`], never wider than the pane.
pub(crate) fn card_cols(content: usize, cols: u16) -> u16 {
    let want = u16::try_from(content.saturating_add(2)).unwrap_or(u16::MAX);
    want.max(MIN_COLS).min(cols)
}

/// The y (surface px) of a pop-up `mh` px tall whose bottom edge meets the
/// composer's top edge in pane `r`; clamped at the pane's top when the
/// pop-up is taller than the room above.
///
/// Measured on the content grid the pane is drawn in (`card_inner_cells`,
/// a cell inside the frame on every side), not on `r` itself: counted from
/// the rect, the frame's bottom row stood in for a content row, so the card
/// sat one row low — its bottom stroke on the composer's top border, and
/// `popupband` cleared that border right of the card (loop 30, U4).
pub(crate) fn above_composer(pane: &ChatPane, r: Rect, cw: f32, ch: f32, mh: f32) -> f32 {
    let (cols, rows) = crate::layout::card_inner_cells(r.w, r.h, cw, ch);
    let g = crate::chatplace::grants(pane, cols, rows);
    let composer_top = r.y + ch + f32::from(rows.saturating_sub(g.bottom)) * ch;
    (composer_top - mh).max(r.y)
}

/// A pop-up scene's width in px for a card `cols` wide: the card's own.
/// It kept a column of page to the card's right (`MARGIN_COLS`, so the
/// frame didn't touch the transcript's next word) until the backdrop came
/// in to the frame's stroke (glass survey C#4): the margin was the widest
/// side of a dark rim round the card. The card's shadow parts it from the
/// words beside it now.
pub(crate) fn scene_w(cols: u16, cw: f32) -> f32 {
    f32::from(cols) * cw
}

/// The pop-up as an overlay scene on pane `r`: standing on the composer,
/// flush with the pane's left edge (the composer's own left border), as
/// wide as its cells — and, on its first frames, still rising into place
/// (`popuprise`, read at `now`). Overlay, so the overlay pass backs it with
/// an opaque page and a sheer window holds it solid; floating, so it casts
/// its shadow ([`FLOAT`]).
pub(crate) fn scene(pane: &ChatPane, r: Rect, cw: f32, ch: f32, p: Popup, now: u64) -> PaneScene {
    let h = f32::from(p.rows) * ch;
    let drop = pane.popup_rise.drop_rows(now) * ch;
    // Shifted with the pane's content (`panefit::slack`), so the card's rows
    // and columns stay the content's: `popupband` clears beside it by cell.
    let (ox, oy) = crate::panefit::slack(r, cw, ch);
    PaneScene {
        font: None,
        cells: p.cells,
        x: r.x + ox,
        y: above_composer(pane, r, cw, ch, h) + oy + drop,
        w: scene_w(p.cols, cw),
        h,
        focused: false,
        bordered: false,
        // Exactly its frame, so it casts its own shadow.
        glass: true,
        scan: -1.0,
        lift: FLOAT,
        glint: -1.0,
        pictures: Vec::new(),
        stretch: false,
        overlay: true,
        scroll_px: 0.0,
        paint: Vec::new(),
    }
}

/// How high a floating card rides above the page: the pop-ups, `/keys` and
/// the toasts. Twice the focused pane's lift, so what floats over the panes
/// visibly floats over the one you are in too.
pub(crate) const FLOAT: f32 = 2.0;

#[cfg(test)]
#[path = "popupplace_tests.rs"]
mod tests;
