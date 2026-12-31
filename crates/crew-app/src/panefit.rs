//! Pane geometry application: assign pixel rects and resize PTYs when the
//! derived cell grid changes (split from `pane.rs` for the 200-line cap).
use crate::layout::Rect;
use crate::pane::{Pane, PaneContent};
use crew_term::{GridSize, TermModel};

/// Assign one pane's pixel rect and resize its PTY (Terminal only) when the
/// derived grid changes. Reserves a one-cell border ring (fieldset card).
pub fn relayout_one(pane: &mut Pane, rect: Rect, cell_w: f32, cell_h: f32) {
    pane.rect = rect;
    // The frame is in the window's cell; what it holds, in the pane's own.
    let (pw, ph) = crate::panefont::cell(pane, cell_w, cell_h);
    if let PaneContent::Terminal(t) = &mut pane.content {
        // How big a cell is in pixels decides how many rows a picture the
        // program sends has to reserve (see `crew_term::PlacedImage`).
        t.pty.set_cell_px(pw.round() as u32, ph.round() as u32);
    }
    let inner = crate::layout::card_inner_cells(rect.w, rect.h, cell_w, cell_h);
    let (cols, rows) = crate::panefont::fit(pane, inner, (cell_w, cell_h), (pw, ph));
    let cols = cols.saturating_sub(content_inset(&pane.content)).max(1);
    let new_grid = match &pane.content {
        // What its core will hold, or clicks would be measured in another grid.
        PaneContent::Terminal(_) => GridSize { cols, rows }.floored(),
        _ => GridSize { cols, rows },
    };
    if new_grid != pane.grid {
        if let PaneContent::Terminal(t) = &mut pane.content {
            // A new size is not news: rows gained or rewrapped are no output, neither
            // unread nor a sign that the program is at work.
            let (shell, seen) = (t.pty.shell_lines(), t.pty.lines_seen());
            // What the program dropped so far is said in the old line numbers.
            t.images.sync(t.pty.take_image_wipes(), t.pty.take_images());
            t.pty.resize(new_grid);
            if let Some(map) = t.pty.take_rewrap() {
                t.spans.rewrapped(&map);
                t.images.rewrapped(&map);
                t.find.iter_mut().for_each(|f| f.rewrapped(&map));
            }
            t.read_at = crate::unread::resized(t.read_at, shell, t.pty.shell_lines());
            t.tail.gist.resized(seen, t.pty.lines_seen());
            // The grid reflowed: an open find bar's coordinates went with it.
            if let Some(f) = t.find.as_mut() {
                f.refresh(&t.pty);
            }
        }
        pane.grid = new_grid;
        // A document being edited re-wrapped: only the caret's byte survives (`docwin::refit`).
        if let PaneContent::View(v) = &mut pane.content {
            v.relayout_caret(cols, rows);
        }
    }
}

/// Columns a pane's content stands in from the first column inside its
/// frame. That column starts half a cell past the frame's stroke: a chat
/// indents its own text one more and reads a cell and a half off the rule,
/// while a shell beside it started on the stroke's heels (glass survey C#6).
/// A terminal takes the column here, so its pty is a column narrower and
/// its cells, clicks and selection move together (`paneview`,
/// `CrewApp::cursor_rowcol`).
pub const TERM_INSET: u16 = 1;

/// [`TERM_INSET`] for a terminal; nothing for a pane that sets its own.
pub fn content_inset(content: &PaneContent) -> u16 {
    match content {
        PaneContent::Terminal(_) => TERM_INSET,
        _ => 0,
    }
}

/// The frame's inner cells, `(cols, rows)`: the grid's, with the column a
/// terminal gives its pty back ([`content_inset`]). The card is drawn this
/// big — built from a shell's grid alone, its corner buttons and right-hand
/// badges stood a cell further in than every other pane's (glass survey G4)
/// and off their click targets (`cardchrome::btn_rect`). A pane whose text
/// has a size of its own (`panefont`) keeps the window's cells instead.
pub fn frame_cells(p: &Pane) -> (u16, u16) {
    crate::panefont::frame(p).unwrap_or((p.grid.cols + content_inset(&p.content), p.grid.rows))
}

/// [`content_inset`] in px for cells `cw` wide.
pub fn inset_px(content: &PaneContent, cw: f32) -> f32 {
    f32::from(content_inset(content)) * cw
}

/// Half the px card `r` has past its whole cells, per axis, in whole px.
/// The frame stretches to the rect's edges while the content is laid in
/// whole cells, and all of that remainder fell right and below: a chat's
/// composer stood 8px off the left rule and 15 off the right, row 0 sat
/// 8px under the top rule and the last row 18 above the bottom one (glass
/// survey D-H2). Split, the content sits in the middle of its frame.
pub fn slack(r: Rect, cw: f32, ch: f32) -> (f32, f32) {
    let half = |len: f32, cell: f32| ((len - (len / cell).floor() * cell) / 2.0).floor();
    (half(r.w, cw).max(0.0), half(r.h, ch).max(0.0))
}

/// Where pane content's first cell is drawn in card `r`: a cell past the
/// frame ([`content_inset`] more for a terminal, in the content's own
/// `cell`), plus the card's [`slack`]. `paneview` draws there and
/// `cursor_rowcol` reads from there.
pub fn content_origin(
    r: Rect,
    content: &PaneContent,
    (cw, ch): (f32, f32),
    cell: (f32, f32),
) -> (f32, f32) {
    let (ox, oy) = slack(r, cw, ch);
    (r.x + cw + inset_px(content, cell.0) + ox, r.y + ch + oy)
}

/// [`content_origin`] for pane `p` in its own rect, its content in its own
/// cell (`panefont`).
pub fn origin(p: &Pane, cw: f32, ch: f32) -> (f32, f32) {
    let own = crate::panefont::cell(p, cw, ch);
    content_origin(p.rect, &p.content, (cw, ch), own)
}

/// Assign pixel rects to panes (zipped in order). Thin wrapper over `relayout_one`.
pub fn relayout(panes: &mut [Pane], rects: &[Rect], cell_w: f32, cell_h: f32) {
    for (pane, &rect) in panes.iter_mut().zip(rects.iter()) {
        relayout_one(pane, rect, cell_w, cell_h);
    }
}

#[cfg(all(test, unix))]
#[path = "terminset_tests.rs"]
mod tests;

#[cfg(all(test, unix))]
#[path = "panefittall_tests.rs"]
mod tall_tests;

#[cfg(all(test, unix))]
#[path = "panefitwide_tests.rs"]
mod wide_tests;
