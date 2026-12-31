//! One end of a selection in a transcript ([`crate::chatsel`]): a line of a
//! card, a column, and the words that were there.
//!
//! The line alone is not enough. A tool block stands under its card while the
//! reply streams and over it once settled, a thought folds, a markdown line
//! loses its stars: counted from the header, the end would come to rest on
//! text nobody selected. So it is looked for in its card by its words, and
//! with those gone the selection has lapsed.
use crate::chatbody::CardLine;
use crate::chathold::{Hold, Laid};

/// A place in the laid transcript, `(line, column)`: reading order.
pub(crate) type Spot = (usize, u16);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct End {
    pub(crate) hold: Hold,
    col: u16,
    /// The line up to and with `col`.
    words: String,
}

/// `line` up to and with column `to`, without its trailing blanks and the
/// caret of a reply being typed.
fn words(line: &CardLine, to: u16) -> String {
    let mut col = 0;
    let mut out = String::new();
    for cell in line {
        if col > to {
            break;
        }
        out.push(cell.c);
        col += crate::chatwidth::char_w(cell.c) as u16;
    }
    out.truncate(out.trim_end_matches([' ', '\u{258c}']).len());
    out
}

impl End {
    /// Column `col` of line `at` of `lines`, `l`'s own.
    pub(crate) fn at(l: &Laid<'_>, lines: &[CardLine], at: usize, col: u16) -> Option<Self> {
        Some(Self {
            hold: l.hold(at)?,
            col,
            words: words(lines.get(at)?, col),
        })
    }

    /// Where it is now; `None` when its card or its words are gone. With the
    /// button still down (`held`) its place will do for its words: a line
    /// being worked on redraws itself (a thought counts its seconds) under a
    /// pointer that is on it.
    pub(crate) fn spot(&self, l: &Laid<'_>, lines: &[CardLine], held: bool) -> Option<Spot> {
        let at = l.line_of(&self.hold)?;
        let line = lines.get(at)?;
        let own = || self.told(l, lines, at, &words(line, u16::MAX));
        own().or(held.then_some((at, self.col)))
    }

    /// [`End::spot`] by its words, `now` being what line `at` says.
    fn told(&self, l: &Laid<'_>, lines: &[CardLine], at: usize, now: &str) -> Option<Spot> {
        let home = l.home(&self.hold)?;
        let is = |now: &str| now.starts_with(&self.words);
        // A header's clock ticks and a blank line is like any other: those
        // are held by their place. The last word of a line still being typed
        // may have wrapped off its end.
        let cut = !now.is_empty() && self.words.starts_with(now);
        if self.hold.is_header() || self.words.is_empty() || is(now) || cut {
            return Some((at, self.col));
        }
        home.filter(|&i| lines.get(i).is_some_and(|line| is(&words(line, u16::MAX))))
            .min_by_key(|i| i.abs_diff(at))
            .map(|i| (i, self.col))
    }
}

#[cfg(all(test, unix))]
#[path = "chatselend_tests.rs"]
mod tests;
