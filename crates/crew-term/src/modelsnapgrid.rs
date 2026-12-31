//! A grid written as the text and SGR that redraw it, and the cap: which of
//! the oldest scrollback rows a snapshot leaves out.
use super::{pen, pen_of, plain};
use alacritty_terminal::grid::{Cursor, Dimensions, Grid};
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::vte::ansi::{CharsetIndex, StandardCharset};

/// The scrollback a snapshot carries beyond the rows it always writes:
/// `text` is those rows pre-written, and `trimmed` older rows are left out.
pub(super) struct History {
    pub(super) text: String,
    pub(super) trimmed: usize,
}

impl History {
    /// No scrollback beyond what must go: the size of the fixed part.
    pub(super) fn none(g: &Grid<Cell>) -> Self {
        let keep = keep(g);
        Self {
            text: String::new(),
            trimmed: (keep - top(g)) as usize,
        }
    }

    /// As many of the newest logical lines as fit in `budget` bytes. A line
    /// that soft-wraps over several rows goes whole or not at all, so the
    /// fresh core reflows it the same way on a resize.
    pub(super) fn newest(g: &Grid<Cell>, budget: usize) -> Self {
        let (top, mut from) = (top(g), keep(g));
        let mut kept: Vec<String> = Vec::new();
        let mut used = 0;
        while from > top {
            let mut start = from - 1;
            while start > top && wrapped(g, start - 1) {
                start -= 1;
            }
            let mut piece = String::new();
            rows(&mut piece, g, start, from - 1);
            if used + piece.len() > budget {
                break;
            }
            used += piece.len();
            kept.push(piece);
            from = start;
        }
        kept.reverse();
        Self {
            text: kept.concat(),
            trimmed: (from - top) as usize,
        }
    }
}

fn top(g: &Grid<Cell>) -> i32 {
    -(g.history_size() as i32)
}

/// The first row always written: the screen's top, or higher when a line
/// that soft-wraps onto the screen starts in the scrollback.
fn keep(g: &Grid<Cell>) -> i32 {
    let (top, mut l) = (top(g), 0);
    while l > top && wrapped(g, l - 1) {
        l -= 1;
    }
    l
}

fn wrapped(g: &Grid<Cell>, l: i32) -> bool {
    g[Line(l)][Column(g.columns() - 1)]
        .flags
        .contains(Flags::WRAPLINE)
}

/// Rows `from..=to`, each ending with a plain pen, and a newline after every
/// row that does not soft-wrap — except the screen's last, which would scroll.
/// Every row a non-wrapping row follows starts from a plain pen, so pieces
/// written apart join into exactly the bytes written in one go.
fn rows(o: &mut String, g: &Grid<Cell>, from: i32, to: i32) {
    let (cols, bottom) = (g.columns(), g.screen_lines() as i32 - 1);
    let mut cur = plain();
    for l in from..=to {
        let row = &g[Line(l)];
        let wraps = wrapped(g, l);
        let end = match wraps {
            true => cols,
            false => (0..cols)
                .rev()
                .find(|&j| row[Column(j)] != Cell::default())
                .map_or(0, |j| j + 1),
        };
        for j in 0..end {
            let c = &row[Column(j)];
            if c.flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }
            let p = pen_of(c);
            pen(o, &cur, &p);
            cur = p;
            o.push(c.c);
            if c.c == '\t' {
                o.push_str(&format!("\x1b[{}G", j + 2));
            }
            marks_out(o, c);
        }
        if l < bottom && !wraps {
            pen(o, &cur, &plain());
            cur = plain();
            o.push_str("\r\n");
        }
    }
    pen(o, &cur, &plain());
}

/// What cell `c` holds past its character. The rows are written with mode 2027
/// off, so characters laid out one by one stay so. In a two-column cell it may
/// be an emoji of its own, or be what made the cell two: those go in with the
/// mode on (`term/cluster.rs`).
fn marks_out(o: &mut String, c: &Cell) {
    let marks = c.zerowidth().unwrap_or(&[]);
    let whole = !marks.is_empty() && c.flags.contains(Flags::WIDE_CHAR);
    o.push_str(if whole { "\x1b[?2027h" } else { "" });
    o.extend(marks);
    o.push_str(if whole { "\x1b[?2027l" } else { "" });
}

/// Grid `g` from the top-left corner: `history`'s rows, then every row from
/// the always-written part to the screen's bottom.
pub(super) fn grid_out(o: &mut String, g: &Grid<Cell>, history: &History) {
    o.push_str("\x1b[0m\x1b]8;;\x1b\\");
    o.push_str(&history.text);
    rows(o, g, keep(g), g.screen_lines() as i32 - 1);
}

/// Put the cursor `c` of grid `g` back: position, a pending wrap (by
/// writing its character again, in ASCII so nothing is remapped, from the
/// first of its columns), pen, then the G0–G3 charsets. Mode 2027 is off.
pub(super) fn cursor_out(o: &mut String, g: &Grid<Cell>, c: &Cursor<Cell>, top: i32) {
    o.push_str("\x1b(B\x0f\x1b[0m\x1b]8;;\x1b\\");
    let mut at = c.point;
    if c.input_needs_wrap && g[at].flags.contains(Flags::WIDE_CHAR_SPACER) {
        at.column -= 1;
    }
    let (line, col) = (at.line.0 - top + 1, at.column.0 + 1);
    o.push_str(&format!("\x1b[{line};{col}H"));
    if c.input_needs_wrap {
        let cell = &g[at];
        pen(o, &plain(), &pen_of(cell));
        o.push(cell.c);
        marks_out(o, cell);
        pen(o, &pen_of(cell), &plain());
    }
    pen(o, &plain(), &pen_of(&c.template));
    for (idx, ch) in [
        (CharsetIndex::G0, '('),
        (CharsetIndex::G1, ')'),
        (CharsetIndex::G2, '*'),
        (CharsetIndex::G3, '+'),
    ] {
        let set = match c.charsets[idx] {
            StandardCharset::Ascii => 'B',
            StandardCharset::SpecialCharacterAndLineDrawing => '0',
        };
        o.push_str(&format!("\x1b{ch}{set}"));
    }
}
