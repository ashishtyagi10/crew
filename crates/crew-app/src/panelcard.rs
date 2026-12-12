//! Fieldset card for a *non-pane* panel (sidebar, welcome, command menu,
//! update card): an inset content buffer plus a dim border card carrying the
//! legend, pushed as two [`PaneScene`]s so the border never shifts the content.
//! The pane version (with focus, status glyphs) lives in
//! [`crate::panecard`]; this is the plain box on the one canvas.
use crew_render::{CellView, Paint, PaneScene};

use crate::layout::Rect;

/// Push a fieldset card into `scenes`: `content` builds the interior cells at
/// the inset `(cols, rows)` grid; a dim `legend`-titled border frames it.
pub fn push_card(
    scenes: &mut Vec<PaneScene>,
    rect: Rect,
    cw: f32,
    ch: f32,
    legend: &str,
    content: impl FnOnce(u16, u16) -> Vec<CellView>,
) {
    push_card_titled(
        scenes,
        rect,
        cw,
        ch,
        legend,
        crew_theme::theme().legend_off,
        content,
    );
}

/// A card that is collapsing out of existence: the frame at `assemble_t` with
/// no interior at all. Ghosts carry no content — the pane is already gone, and
/// drawing its last frame's text would be showing the user something that no
/// longer exists.
pub fn push_ghost(
    scenes: &mut Vec<PaneScene>,
    rect: Rect,
    cw: f32,
    ch: f32,
    legend: &str,
    assemble_t: f32,
) {
    let (icols, irows) = crate::layout::card_inner_cells(rect.w, rect.h, cw, ch);
    scenes.push(PaneScene {
        font: None,
        cells: crate::panecard::pane_card(
            icols,
            irows,
            &crate::panecard::Bar {
                title: legend,
                assemble_t,
                ..Default::default()
            },
        ),
        x: rect.x,
        y: rect.y,
        w: rect.w,
        h: rect.h,
        focused: false,
        bordered: false,
        // A collapsing frame keeps its sheet, so the card fades as one object
        // rather than shedding its glass first.
        glass: true,
        scan: -1.0,
        lift: 0.0,
        glint: -1.0,
        pictures: Vec::new(),
        stretch: true,
        overlay: false,
        scroll_px: 0.0,
        paint: Vec::new(),
    });
}

/// Same as [`push_card`], but with the legend text drawn in `title_fg`
/// instead of the default dim `legend_off` — for legends that need to call
/// out for attention (e.g. the parked-update restart reminder).
pub fn push_card_titled(
    scenes: &mut Vec<PaneScene>,
    rect: Rect,
    cw: f32,
    ch: f32,
    legend: &str,
    title_fg: (u8, u8, u8),
    content: impl FnOnce(u16, u16) -> Vec<CellView>,
) {
    push_card_art(scenes, rect, cw, ch, legend, title_fg, |cols, rows| {
        (content(cols, rows), Vec::new())
    });
}

/// [`push_card_titled`] for a card that also *draws*: `content` returns its
/// cells and the sub-cell [`Paint`] rectangles beneath them (see
/// [`crate::plot`]). Paint is in the interior's own cell coordinates — the
/// same origin the cells are laid out from — so a widget never has to know
/// where the card sits or how thick its frame is.
pub fn push_card_art(
    scenes: &mut Vec<PaneScene>,
    rect: Rect,
    cw: f32,
    ch: f32,
    legend: &str,
    title_fg: (u8, u8, u8),
    content: impl FnOnce(u16, u16) -> (Vec<CellView>, Vec<Paint>),
) {
    let (icols, irows) = crate::layout::card_inner_cells(rect.w, rect.h, cw, ch);
    let frame = crate::modernring::gradient_card(
        icols + 2,
        irows + 2,
        legend,
        crew_theme::theme().border_normal,
        title_fg,
        crew_theme::theme().page_bg,
    );
    push_framed(scenes, rect, cw, ch, frame, content(icols, irows), 0.0);
}

/// The two scenes every panel card is: the inset interior, then its `frame`
/// over the full rect on the frosted sheet, raised `lift` off the page (0
/// rests on it; 1 is a focused pane's rise, and marks the card focused).
pub(crate) fn push_framed(
    scenes: &mut Vec<PaneScene>,
    rect: Rect,
    cw: f32,
    ch: f32,
    frame: Vec<CellView>,
    (cells, paint): (Vec<CellView>, Vec<Paint>),
    lift: f32,
) {
    scenes.push(PaneScene {
        font: None,
        cells,
        paint,
        x: rect.x + cw,
        y: rect.y + ch,
        w: (rect.w - 2.0 * cw).max(0.0),
        h: (rect.h - 2.0 * ch).max(0.0),
        focused: false,
        bordered: false,
        glass: false,
        scan: -1.0,
        lift: 0.0,
        glint: -1.0,
        pictures: Vec::new(),
        stretch: false,
        overlay: false,
        scroll_px: 0.0,
    });
    scenes.push(PaneScene {
        font: None,
        cells: frame,
        x: rect.x,
        y: rect.y,
        w: rect.w,
        h: rect.h,
        focused: lift >= 1.0,
        bordered: false,
        // Panels are cards on the same canvas as panes, so they get the same
        // sheet. The popups (command menu, attach, key prompt) are `overlay`
        // scenes and stay opaque by design — the glass pass skips them.
        glass: true,
        scan: -1.0,
        lift,
        glint: -1.0,
        // The frame fills its rect to the pixel, so the nav's cards keep the
        // same gutter as every other card.
        pictures: Vec::new(),
        stretch: true,
        overlay: false,
        scroll_px: 0.0,
        paint: Vec::new(),
    });
}

#[cfg(test)]
#[path = "panelcard_tests.rs"]
mod tests;
