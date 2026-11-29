//! Copy mode on the pane: the caret as one lit cell, and a legend row that
//! says the mode is on and what its keys do. A mode that eats every key has to
//! say so where you are looking (as `hintlegend` does for hint mode), or a
//! pane that has stopped answering looks hung.
//!
//! The caret takes the find bar's current-match colour: it is already the
//! theme's "this is the cell to look at" ink, floored for both a dark and a
//! light page, and it cannot be mistaken for the selection's blue. The
//! selection itself is the terminal's own (`crew-term` paints it in the cells
//! it hands back), so a keyboard selection and a mouse one look the same.
use crate::copymode::CopyMode;
use crate::copymotion::Kind;
use crew_render::CellView;
use crew_term::PtyTerm;

/// The legend forms, longest first; all but the last name the way out (esc),
/// and the last is the mode's bare name, for a pane too narrow for more. `{}`
/// is the selection's shape, empty when none is on.
const FORMS: &[&str] = &[
    "COPY{} \u{b7} hjkl w b e 0 ^ $ g G move \u{b7} v V ^v select \u{b7} y yank \u{b7} esc leave",
    "COPY{} \u{b7} v V ^v select \u{b7} y yank \u{b7} esc leave",
    "COPY{} \u{b7} y yank \u{b7} esc",
    "COPY{}",
];

/// The legend that fits `cols` from column 1 with a column of air.
pub(crate) fn legend(cols: u16, sel: Option<Kind>) -> String {
    let shape = match sel {
        None => "",
        Some(Kind::Char) => " CHAR",
        Some(Kind::Line) => " LINE",
        Some(Kind::Block) => " BLOCK",
    };
    let room = usize::from(cols.saturating_sub(2));
    let fits = |s: &str| crate::chatwidth::str_w(&s.replace("{}", shape)) <= room;
    let form = FORMS.iter().find(|s| fits(s)).or(FORMS.last()).copied();
    form.unwrap_or("").replace("{}", shape)
}

/// The caret's colour: the find bar's current match, lifted on a dark page
/// where that colour is itself dim.
fn caret_bg() -> (u8, u8, u8) {
    let t = crew_theme::theme();
    match t.dark {
        true => crate::anim::lerp_rgb(t.find_hl_bg, t.ink, 0.35),
        false => t.find_hl_bg,
    }
}

/// Stamp the caret and the legend over the pane's cells.
pub(crate) fn paint(cells: &mut Vec<CellView>, m: &CopyMode, pty: &PtyTerm, cols: u16, rows: u16) {
    let t = crew_theme::theme();
    let caret = m.row(pty, rows).filter(|_| m.caret.col < cols);
    if let Some(row) = caret {
        let bg = caret_bg();
        // A blank cell may not be in the list at all: it is drawn anyway.
        let at = cells
            .iter()
            .position(|c| c.row == row && c.col == m.caret.col)
            .unwrap_or_else(|| {
                cells.push(CellView {
                    col: m.caret.col,
                    row,
                    c: ' ',
                    fg: t.ink,
                    ..Default::default()
                });
                cells.len() - 1
            });
        let cell = &mut cells[at];
        // The ink was floored against the page it sat on; re-floor it against
        // the caret, or the letter under it is the one thing unread.
        cell.fg = crew_theme::readable::enforced(cell.fg, bg, crew_theme::contrast::text_floor());
        cell.bg = bg;
        cell.mark = true;
    }
    // The row the caret is not on, so the legend never hides it.
    if rows >= 2 && cols >= 4 {
        let row = if caret == Some(rows - 1) { 0 } else { rows - 1 };
        stamp(cells, &legend(cols, m.sel.map(|s| s.0)), row, cols);
    }
}

/// `text` on `row` over a band of its own: `COPY` in the ink, its keys muted.
fn stamp(cells: &mut Vec<CellView>, text: &str, row: u16, cols: u16) {
    let t = crew_theme::theme();
    let band = crate::anim::lerp_rgb(t.page_bg, t.ink, 0.10);
    cells.retain(|c| c.row != row);
    let floor = 4.5;
    let word = text.split(' ').next().map_or(0, str::len);
    for col in 0..cols {
        cells.push(CellView {
            col,
            row,
            c: ' ',
            bg: band,
            ..Default::default()
        });
    }
    let styled = text
        .chars()
        .enumerate()
        .map(|(i, c)| (c, if i < word { t.ink } else { t.text_muted }));
    crate::chatwidth::place_row(1, cols, styled, |x, c, marks, fg| {
        if let Some(cell) = cells.iter_mut().rev().find(|k| k.row == row && k.col == x) {
            cell.c = c;
            cell.marks = marks;
            cell.fg = crew_theme::readable::enforced(fg, band, floor);
        }
    });
}

#[cfg(all(test, unix))]
#[path = "copymodedraw_tests.rs"]
mod tests;
