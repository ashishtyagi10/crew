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
    /// The layout's: a code field's padding, a heading's badge.
    Chrome,
    /// The first of the text on a row that goes on from the row above. What
    /// stands before it, a hanging indent or a `↪`, is the layout's; a second
    /// one on the row says nothing new. It holds how many blanks of the line
    /// lie between it and the last ink above: a wrap takes the space it
    /// breaks at, and the end of a drawn row is padding to a reader.
    On(u16),
    /// Somewhere on a row that is no line of the message at all: a
    /// fence's language, the blank row closing its field, a heading's rule.
    Row,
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

/// `line` is all the layout's: nothing of it is lit, and it is not copied, not
/// even as a blank line. (A command with a line break after it runs when it
/// is pasted.)
pub(crate) fn no_line(line: &CardLine) -> bool {
    line.iter().any(|c| c.lay == Lay::Row)
}

/// The column of each cell of `line` that is text; `None` for one that is not.
/// A cell of no width (a tab, an accent) is in the column of the character
/// before it, or of the one after it at the head of the text.
pub(crate) fn text_cols(line: &CardLine) -> Vec<Option<u16>> {
    if no_line(line) {
        return vec![None; line.len()];
    }
    let on = line.iter().position(|c| matches!(c.lay, Lay::On(_)));
    // Column 0 is the card's margin, or the thread's trunk down it; in a
    // plain file with no gutter it is the file's own first character.
    let margin = |c: char| c == ' ' || c == crate::chattrunk::TRUNK;
    let (mut col, mut before) = (0, None);
    let mut out = Vec::with_capacity(line.len());
    for (i, cell) in line.iter().enumerate() {
        let w = crate::chatwidth::char_w(cell.c) as u16;
        let seat0 = i == 0 && cell.src.is_none() && margin(cell.c);
        let seats = cell.lay == Lay::Chrome || seat0;
        let text = !seats && on.is_none_or(|on| i >= on);
        let at = before.filter(|_| w == 0).unwrap_or(col);
        out.push(text.then_some(at));
        if text && w > 0 {
            before = Some(col);
        }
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

#[cfg(all(test, unix))]
#[path = "chatlay_tests.rs"]
mod tests;

#[cfg(all(test, unix))]
#[path = "chatlaycode_tests.rs"]
mod code_tests;
