//! What of a laid transcript row is the message's own text, and what the
//! layout put there to seat it.
//!
//! A row of cells says neither. Copied as drawn, a paragraph pasted with a
//! line break wherever the pane had wrapped it, every line one column in, and
//! a long command out of a code block came as two, a `↪` between them. So the
//! layout says it on the cells it makes ([`Lay`]), and what a selection lights
//! and what it copies both read it back here.
use crate::chatbody::CardLine;

/// Whose a cell is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Lay {
    /// The message's, or a mark that stands for part of it (a bullet).
    #[default]
    Text,
    /// The layout's: a code field's padding and its language, a
    /// wrapped row's `↪`.
    Chrome,
    /// The first of the text on a row that goes on from the row above. What
    /// stands before it is a hanging indent. It holds how many blanks of the
    /// line lie between it and the last ink above: a wrap takes the space it
    /// breaks at, and the end of a drawn row is padding to a reader.
    On(u16),
}

impl Lay {
    /// For a row that goes on after `before`, all of its line that came first.
    pub(crate) fn on(before: &[char]) -> Self {
        let blanks = before.iter().rev().take_while(|c| c.is_whitespace());
        Self::On(blanks.count().min(u16::MAX.into()) as u16)
    }
}

/// `line` goes on from the row above: how many blanks lie between.
pub(crate) fn goes_on(line: &CardLine) -> Option<usize> {
    line.iter().find_map(|c| match c.lay {
        Lay::On(n) => Some(n.into()),
        _ => None,
    })
}

/// The column of each cell of `line` that is text; `None` for one that is
/// not, and for a mark, which rides the character before it.
pub(crate) fn text_cols(line: &CardLine) -> Vec<Option<u16>> {
    let on = line.iter().position(|c| matches!(c.lay, Lay::On(_)));
    // Column 0 is the card's margin, or the thread's trunk down it.
    let margin = |c: char| c == ' ' || c == crate::chattrunk::TRUNK;
    let mut col = 0;
    let mut out = Vec::with_capacity(line.len());
    for (i, cell) in line.iter().enumerate() {
        let w = crate::chatwidth::char_w(cell.c) as u16;
        let seats = cell.lay == Lay::Chrome || (i == 0 && margin(cell.c));
        let text = w > 0 && !seats && on.is_none_or(|on| i >= on);
        out.push(text.then_some(col));
        col += w;
    }
    out
}

/// Rows of text put back into the lines they were wrapped from: each with
/// what [`goes_on`] says of it.
pub(crate) fn unwrapped(rows: impl Iterator<Item = (Option<usize>, String)>) -> String {
    let mut out = String::new();
    // Blanks owed once more of the line follows; none at a line's end.
    let mut owed = 0;
    for (i, (on, text)) in rows.enumerate() {
        match on {
            // The first row taken has nothing above it to go on from.
            Some(n) if !out.is_empty() => owed = n,
            Some(_) => {}
            None => {
                owed = 0;
                out.extend((i > 0).then_some('\n'));
            }
        }
        if !text.is_empty() {
            out.extend(std::iter::repeat_n(' ', std::mem::take(&mut owed)));
            out.push_str(&text);
        }
    }
    out
}

#[cfg(test)]
#[path = "chatlay_tests.rs"]
mod tests;
