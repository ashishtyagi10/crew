//! What of a numbered row is the file's and what the viewer put beside it,
//! said on the cells the way a transcript's layout says it ([`Lay`]): a
//! selection neither lights nor copies a line number, and a line the pane
//! wrapped is one line again.
use crate::chatbody::{CardCell, CardLine};
use crate::chatlay::Lay;

/// `cell`, as a gutter's.
pub(super) fn chrome(mut cell: CardCell) -> CardCell {
    cell.lay = Lay::Chrome;
    cell
}

/// `line`, as a row the viewer wrote: no line of the file.
pub(super) fn aside(mut line: CardLine) -> CardLine {
    for cell in &mut line {
        cell.lay = Lay::Row;
    }
    line
}

/// Mark `line`'s cells before `body_at` as the gutter's, and its text as going
/// on from the row `above` when that is the same line of the file.
pub(super) fn seat(line: &mut CardLine, body_at: usize, above: Option<&CardLine>) {
    for cell in line.iter_mut().take(body_at) {
        cell.lay = Lay::Chrome;
    }
    if let (Some(above), Some(cell)) = (above, line.get_mut(body_at)) {
        cell.lay = Lay::on(&above.iter().map(|c| c.c).collect::<Vec<_>>());
    }
}
