//! What a selection between two places of laid text takes, a transcript's
//! ([`crate::chatsel`]) or a document's being read
//! ([`crate::viewpane::readsel`]): the cells between them, or whole words or
//! lines at both ends after a click run.
use crate::chatbody::CardLine;
use crate::chatselend::Spot;
use crate::gridmark::Grain;

/// The first and last spot taken of `lines`, `cols` wide, from a press at
/// `from` to `to`; with no `to` yet, what the click run alone took.
pub(crate) fn span(
    lines: &[CardLine],
    cols: usize,
    (from, to): (Spot, Option<Spot>),
    grain: Grain,
) -> Option<(Spot, Spot)> {
    if grain == Grain::Cell {
        return to.map(|to| (from.min(to), from.max(to)));
    }
    let to = to.unwrap_or(from);
    let (mut a, mut b) = (from.0.min(to.0), from.0.max(to.0));
    if grain == Grain::Line {
        // A wrapped line is one line, as it is to a terminal.
        let goes_on = |i: usize| lines.get(i).and_then(crate::chatlay::goes_on).is_some();
        while a > 0 && goes_on(a) {
            a -= 1;
        }
        while goes_on(b + 1) {
            b += 1;
        }
        return Some(((a, 0), (b, u16::MAX)));
    }
    // The widening every other pane does, over the two rows that matter.
    let mut cells = cells_of(lines.get(a)?, 0, cols);
    if b > a {
        cells.extend(cells_of(lines.get(b)?, 1, cols));
    }
    let cell = |s: Spot| (s.1, u16::from(s.0 > a));
    let sel = crate::gridwiden::widen(&cells, 0, cell(from), cell(to), false)?;
    let spot = |(col, row): (u16, u16)| (if row == 0 { a } else { b }, col);
    let (x, y) = (spot(sel.anchor), spot(sel.cursor));
    Some((x.min(y), x.max(y)))
}

fn cells_of(line: &CardLine, row: u16, cols: usize) -> Vec<crew_render::CellView> {
    crate::chatplace::line_cells(row, line, cols as u16, Default::default())
}
