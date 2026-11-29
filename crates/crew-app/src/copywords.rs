//! The word keys (`w`, `b`, `e`) of copy mode, and the walker they share.
//!
//! A word is a run of letters, digits and `_`, or a run of anything else that
//! is not blank (vi's "small word"): `foo.bar` is three words. A line break
//! ends a run, so a word never joins the end of one row to the start of the
//! next, and a blank row is passed over like any other blanks.
//!
//! Word motion works per grid row: a soft-wrapped line is NOT joined, so a
//! word the wrap split reads as two. Yank is unaffected (the terminal's own
//! extraction follows a wrap to its real end). The second column of a wide
//! glyph ([`crew_term::COPY_SPACER`]) is no cell of its own here: the walk
//! steps over it, so the glyph before it carries the class and "你好" is one
//! word.
use crate::copymotion::{Caret, Text};
use crew_term::COPY_SPACER;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Class {
    Blank,
    Word,
    Punct,
}

fn class(c: char) -> Class {
    match c {
        COPY_SPACER => Class::Word,
        ' ' | '\0' | '\t' => Class::Blank,
        c if c.is_alphanumeric() || c == '_' => Class::Word,
        _ => Class::Punct,
    }
}

/// Reads cells by position and steps between them, holding the line it is on
/// so a scan along a row costs one read of it.
pub(crate) struct Walk<'a> {
    text: &'a dyn Text,
    at: i64,
    row: Vec<char>,
}

impl<'a> Walk<'a> {
    pub(crate) fn new(text: &'a dyn Text) -> Self {
        Self {
            text,
            at: i64::MIN,
            row: Vec::new(),
        }
    }

    pub(crate) fn load(&mut self, line: i64) -> &[char] {
        if self.at != line {
            (self.at, self.row) = (line, self.text.line(line));
        }
        &self.row
    }

    pub(crate) fn class(&mut self, p: Caret) -> Class {
        let c = self.load(p.line).get(p.col as usize).copied();
        c.map_or(Class::Blank, class)
    }

    /// The cell after `p`, the next line's first when `p` ends its line.
    /// A wide glyph's spacer column is never a cell of its own.
    pub(crate) fn next(&mut self, p: Caret) -> Option<Caret> {
        let w = self.load(p.line).len();
        if usize::from(p.col) + 1 < w {
            let n = Caret {
                col: p.col + 1,
                ..p
            };
            return match self.load(p.line)[usize::from(n.col)] {
                COPY_SPACER => self.next(n),
                _ => Some(n),
            };
        }
        (p.line < self.text.span().1).then_some(Caret {
            line: p.line + 1,
            col: 0,
        })
    }

    /// The cell before `p`, the previous line's last when `p` starts its line.
    pub(crate) fn prev(&mut self, p: Caret) -> Option<Caret> {
        if p.col > 0 {
            let col = self.glyph_start(p.line, p.col - 1);
            return Some(Caret { col, ..p });
        }
        if p.line <= self.text.span().0 {
            return None;
        }
        let w = self.load(p.line - 1).len();
        let col = self.glyph_start(p.line - 1, w.saturating_sub(1) as u16);
        Some(Caret {
            line: p.line - 1,
            col,
        })
    }

    /// The column one glyph left or right of `c`, over any spacer columns.
    pub(crate) fn skip_spacers(&mut self, c: Caret, right: bool) -> u16 {
        let row = self.load(c.line);
        let mut col = c.col;
        loop {
            col = match right {
                true => col.saturating_add(1),
                false => col.saturating_sub(1),
            };
            let spacer = row.get(col as usize) == Some(&COPY_SPACER);
            if !spacer || col == 0 || usize::from(col) + 1 >= row.len() {
                return col;
            }
        }
    }

    /// `col`, or the glyph's first column when `col` is its spacer.
    pub(crate) fn glyph_start(&mut self, line: i64, col: u16) -> u16 {
        let row = self.load(line);
        let mut col = col;
        while col > 0 && row.get(col as usize) == Some(&COPY_SPACER) {
            col -= 1;
        }
        col
    }

    /// The last cell of `line` with ink on it, or the first when it is blank.
    pub(crate) fn last_ink(&mut self, line: i64) -> u16 {
        let row = self.load(line);
        row.iter()
            .rposition(|&c| class(c) != Class::Blank)
            .unwrap_or(0) as u16
    }

    pub(crate) fn first_ink(&mut self, line: i64) -> u16 {
        let row = self.load(line);
        row.iter()
            .position(|&c| class(c) != Class::Blank)
            .unwrap_or(0) as u16
    }
}

/// `w`: past the rest of this run of one class, then past the blanks. A line
/// break ends a run, so the next line's first word is always the next word. With no
/// word left in the buffer the caret stays where it is.
pub(crate) fn word_next(w: &mut Walk, c: Caret) -> Caret {
    let (mut p, start) = (c, w.class(c));
    while start != Class::Blank && w.class(p) == start {
        match w.next(p) {
            Some(n) if n.line == p.line => p = n,
            Some(n) => {
                p = n;
                break;
            }
            None => return c,
        }
    }
    while w.class(p) == Class::Blank {
        match w.next(p) {
            Some(n) => p = n,
            None => return c,
        }
    }
    p
}

/// `e`: onto the last cell of the next word, or of this one when not on it.
pub(crate) fn word_end(w: &mut Walk, c: Caret) -> Caret {
    let Some(mut p) = w.next(c) else { return c };
    while w.class(p) == Class::Blank {
        match w.next(p) {
            Some(n) => p = n,
            None => return c,
        }
    }
    let cls = w.class(p);
    while let Some(n) = w.next(p).filter(|n| n.line == p.line && w.class(*n) == cls) {
        p = n;
    }
    p
}

/// `b`: onto the first cell of the previous word, or of this one when not on
/// its first cell.
pub(crate) fn word_back(w: &mut Walk, c: Caret) -> Caret {
    let Some(mut p) = w.prev(c) else { return c };
    while w.class(p) == Class::Blank {
        match w.prev(p) {
            Some(n) => p = n,
            None => return c,
        }
    }
    let cls = w.class(p);
    while let Some(n) = w.prev(p).filter(|n| n.line == p.line && w.class(*n) == cls) {
        p = n;
    }
    p
}
