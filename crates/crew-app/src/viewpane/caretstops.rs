//! Where on a rendered row a caret can stand. Split from [`super::caret`],
//! which is about how it moves between those places.
use crate::chatbody::CardLine;

/// The row's caret positions, in order, as `(display column, source byte)`.
///
/// A caret sits **before** the character it is drawn on, which is what makes
/// typing insert where you are looking. That leaves one position no character
/// can provide: the one *after* the last character, where a line is extended
/// and a document is appended to. So each row ends with a stop the renderer
/// drew nothing at — one column past its last sourced character, holding the
/// byte just after it: without it nothing could be added to a document's end.
/// So does text the renderer's own cells cut short: a table's cell, a soft break.
pub(super) fn stops(line: &CardLine) -> Vec<(u16, u32)> {
    let mut out = Vec::new();
    let mut col: u16 = 0;
    let (mut end, mut gap): (Option<(u16, u32)>, Option<(u16, u32)>) = (None, None);
    for cell in line {
        let w = crate::chatwidth::char_w(cell.c) as u16;
        if w == 0 {
            continue;
        }
        match cell.src {
            Some(src) => {
                out.extend(gap.take().filter(|g| g.1 < src));
                out.push((col, src));
                end = super::srcstamp::end_after(cell, col + w, src);
            }
            None => gap = end,
        }
        col += w;
    }
    out.extend(end);
    out
}
