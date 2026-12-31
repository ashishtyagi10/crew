//! crew patch: Unicode mode 2027, one emoji in one place.
//!
//! Upstream gives every character that has a width its own cells, so `👨‍👩‍👧` takes six columns and
//! `👍🏽` four. A program that sets `CSI ? 2027 h` has said it counts two for each, and writes its next
//! character there. While the mode is on, a skin tone, an emoji after a zero-width joiner and the
//! emoji variation selector go into the cell before the cursor, where upstream keeps combining
//! marks, and that cell takes two columns. Off (the default) nothing here runs: a shell's line
//! editor counts the characters one by one, as upstream does.
use unicode_width::UnicodeWidthStr;

use super::{Term, TermMode};
use crate::event::EventListener;
use crate::grid::Dimensions;
use crate::index::{Column, Point};
use crate::term::cell::Flags;

/// The private mode's number.
pub(super) const MODE: u16 = 2027;

const JOINER: char = '\u{200d}';
const EMOJI_STYLE: char = '\u{fe0f}';

/// Whether `c` can go on an emoji before it; the only characters that cost a look at that cell.
fn may_join(c: char) -> bool {
    c == EMOJI_STYLE || matches!(c, '\u{2190}'..='\u{2bff}' | '\u{1f000}'..='\u{1faff}')
}

impl<T: EventListener> Term<T> {
    /// Put `c` into the cell before the cursor if the two are one emoji. `false` leaves it to be
    /// written the usual way.
    ///
    /// Whether they are one is unicode-width's answer for the string, the crate and the question
    /// Rust programs lay their own screens out with: together they are two columns. That
    /// also keeps the joiner's other uses out (`漢` + joiner + `👍` stays two cells).
    pub(super) fn join_cluster(&mut self, c: char) -> bool {
        if !may_join(c) {
            return false;
        }
        let Some(at) = self.cell_before_cursor() else { return false };
        let cell = &self.grid[at.line][at.column];
        let marks = cell.zerowidth().unwrap_or_default();
        let tone = matches!(c, '\u{1f3fb}'..='\u{1f3ff}');
        if c != EMOJI_STYLE && !tone && marks.last() != Some(&JOINER) {
            return false;
        }
        let mut text: String = std::iter::once(cell.c).chain(marks.iter().copied()).collect();
        text.push(c);
        // The `♀` of `🤷‍♀️` comes before the selector that makes it an emoji, and the string counts
        // as one only with both: ask about it as it will be.
        if c != EMOJI_STYLE && !tone {
            text.push(EMOJI_STYLE);
        }
        let wide = cell.flags.contains(Flags::WIDE_CHAR);
        if text.width() != 2 || (c == EMOJI_STYLE && wide) || (!wide && !self.has_room(at)) {
            return false;
        }
        self.grid[at.line][at.column].push_zerowidth(c);
        if !wide {
            self.widen(at);
        }
        true
    }

    /// The first cell of the character the cursor stands right after.
    fn cell_before_cursor(&self) -> Option<Point> {
        let mut at = self.grid.cursor.point;
        if !self.grid.cursor.input_needs_wrap {
            at.column = Column(at.column.0.checked_sub(1)?);
        }
        if self.grid[at.line][at.column].flags.contains(Flags::WIDE_CHAR_SPACER) {
            at.column = Column(at.column.0.checked_sub(1)?);
        }
        Some(at)
    }

    /// Whether the character at `at` can have a second column. Without line wrap one in the last
    /// column cannot: it stays as it is, and what would have joined it is treated as upstream
    /// treats anything past the row's end.
    fn has_room(&self, at: Point) -> bool {
        let columns = self.columns();
        at.column.0 + 1 < columns || (columns > 1 && self.mode.contains(TermMode::LINE_WRAP))
    }

    /// Give the one-column character at `at`, just before the cursor, its second column. In the
    /// row's last column it moves to the next row, as a wide character that does not fit does.
    fn widen(&mut self, at: Point) {
        let columns = self.columns();
        let mut cell = self.grid[at.line][at.column].clone();
        if at.column.0 + 1 >= columns {
            let template = self.grid.cursor.template.clone();
            self.grid.cursor.template.flags.insert(Flags::LEADING_WIDE_CHAR_SPACER);
            self.write_at_cursor(' ');
            self.grid.cursor.template = template;
            self.wrapline();
            self.open_columns(2);
            self.write_at_cursor(' ');
            self.grid.cursor.point.column += 1;
        } else {
            self.open_columns(1);
        }
        // The second column wears what the first does, whatever the pen has become since.
        let first = Point::new(self.grid.cursor.point.line, self.grid.cursor.point.column - 1);
        self.write_at_cursor(' ');
        let spacer = self.grid.cursor_cell();
        (spacer.fg, spacer.bg, spacer.flags) = (cell.fg, cell.bg, cell.flags);
        spacer.flags.insert(Flags::WIDE_CHAR_SPACER);
        cell.flags.insert(Flags::WIDE_CHAR);
        self.grid[first.line][first.column] = cell;

        if self.grid.cursor.point.column.0 + 1 < columns {
            self.grid.cursor.point.column += 1;
        } else {
            self.grid.cursor.input_needs_wrap = true;
        }
    }

    /// In insert mode, move the row right of the cursor `by` columns on.
    fn open_columns(&mut self, by: usize) {
        let (at, columns) = (self.grid.cursor.point, self.columns());
        if self.mode.contains(TermMode::INSERT) && at.column.0 + by < columns {
            self.grid[at.line][at.column..].rotate_right(by);
        }
    }
}
