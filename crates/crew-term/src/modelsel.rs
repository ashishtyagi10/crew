//! Mouse selection on the terminal grid: anchor tracking, drag updates,
//! and selected-text extraction. Split from `model.rs` (child module —
//! parent-private access preserved).
use super::*;

/// Where a drag began, and how to find that text again once it has moved.
#[derive(Clone, Copy)]
pub(super) struct Anchor {
    point: Point,
    ty: SelectionType,
    /// Whether the anchor is the selection's upper end.
    upper: bool,
    /// The line the selection had that end on when it was last set.
    seen: Option<Line>,
}

impl Anchor {
    pub(super) fn new(point: Point, ty: SelectionType) -> Self {
        Self {
            point,
            ty,
            upper: true,
            seen: None,
        }
    }
}

impl TermCore {
    /// Map a viewport cell (0-based from the top-left of the visible area) to a
    /// grid `Point`, inverting the display offset that `cells()` applies — so a
    /// selection lines up while scrolled back into history. Clamped to the grid.
    fn viewport_point(&self, col: u16, row: u16) -> Point {
        let grid = self.term.grid();
        let off = grid.display_offset() as i32;
        let last_col = grid.columns().saturating_sub(1);
        let last_row = grid.screen_lines().saturating_sub(1) as u16;
        Point::new(
            Line(row.min(last_row) as i32 - off),
            Column((col as usize).min(last_col)),
        )
    }

    /// Begin a selection at viewport cell (col, row). `block` selects a
    /// rectangular column range rather than a linear character range.
    ///
    /// Until something extends it this is a MARK: an empty selection, which
    /// has no range (nothing is drawn, nothing is text) but which alacritty
    /// moves with output and drops with its text, like any other.
    pub(crate) fn sel_start(&mut self, col: u16, row: u16, block: bool) {
        let point = self.viewport_point(col, row);
        let ty = if block {
            SelectionType::Block
        } else {
            SelectionType::Simple
        };
        self.term.selection = Some(Selection::new(ty, point, Side::Left));
        self.sel_anchor = Some(Anchor {
            seen: self.sel_end(true),
            ..Anchor::new(point, ty)
        });
    }

    /// Whether a selection, or a mark, is held on text the terminal still has:
    /// alacritty keeps one whose lines have all left a full scrollback.
    pub(crate) fn sel_held(&self) -> bool {
        let kept = self.term.grid().topmost_line()..;
        (self.term.selection.as_ref()).is_some_and(|s| s.intersects_range(kept))
    }

    /// A Shift+click: carry what is held to viewport cell (col, row). False when there
    /// is nothing, or a mark on that very cell: two clicks on one spot select nothing.
    pub(crate) fn sel_extend(&mut self, col: u16, row: u16) -> bool {
        let at = self.viewport_point(col, row);
        let mark = self.term.selection.as_ref().is_some_and(|s| s.is_empty());
        let on_it = mark && self.anchor_now().is_some_and(|a| a.point == at);
        if on_it || !self.sel_held() {
            return false;
        }
        self.sel_update(col, row);
        true
    }

    /// Extend the active selection's end to viewport cell (col, row), keeping
    /// both end cells inclusive whichever way the drag runs.
    ///
    /// The sides cannot be fixed: `to_range` swaps the anchors when the drag
    /// runs backwards but KEEPS their sides, then trims the last cell if
    /// `end.side == Left` and the first if `start.side == Right`. With a
    /// hard-coded (Left, Right) pair a backward drag swapped to (Right, Left)
    /// and lost a character off EACH end — dragging right-to-left across
    /// "hello" copied "ell". Alacritty itself avoids this by deriving the side
    /// from where in the cell the pointer sits; we only have whole cells, so
    /// derive it from the direction instead: the pair must come out (Left,
    /// Right) *after* any swap.
    pub(crate) fn sel_update(&mut self, col: u16, row: u16) {
        let point = self.viewport_point(col, row);
        let Some(mut a) = self.anchor_now() else {
            return;
        };
        let anchor = a.point;
        let (anchor_side, cursor_side) = if point < anchor {
            (Side::Right, Side::Left)
        } else {
            (Side::Left, Side::Right)
        };
        let mut sel = Selection::new(a.ty, anchor, anchor_side);
        sel.update(point, cursor_side);
        self.term.selection = Some(sel);
        a.upper = point >= anchor;
        a.seen = self.sel_end(a.upper);
        self.sel_anchor = Some(a);
    }

    /// The line the selection holds its `upper` (or lower) end on now.
    fn sel_end(&self, upper: bool) -> Option<Line> {
        let mut sel = self.term.selection.clone()?;
        if sel.is_empty() {
            // A mark has no range to ask: send its far end to the grid's corner.
            let grid = self.term.grid();
            let (point, side) = match upper {
                true => ((grid.bottommost_line(), grid.last_column()), Side::Right),
                false => ((grid.topmost_line(), Column(0)), Side::Left),
            };
            sel.update(Point::new(point.0, point.1), side);
        }
        let range = sel.to_range(&self.term)?;
        Some(if upper { range.start } else { range.end }.line)
    }

    /// The anchor as a grid point NOW. Grid lines count from the live screen's
    /// top, so output, a scroll region or a taller window moves the anchored
    /// text to another line. alacritty moves its own selection for all of
    /// them; as `sel_update` builds a new one, the anchor moves by as much as
    /// the old one did. A selection it dropped says nothing, and the anchor
    /// stays where it was; either way it is held inside the grid.
    fn anchor_now(&self) -> Option<Anchor> {
        let mut a = self.sel_anchor?;
        let grid = self.term.grid();
        match (a.seen, self.sel_end(a.upper)) {
            (Some(was), Some(now)) => a.point.line += now - was,
            // Kept, yet with no range: all of it has left a full scrollback.
            (Some(_), None) if self.term.selection.is_some() => {
                a.point.line = grid.topmost_line();
            }
            _ => {}
        }
        a.point.line = a
            .point
            .line
            .clamp(grid.topmost_line(), grid.bottommost_line());
        a.point.column = a.point.column.min(grid.last_column());
        Some(a)
    }

    /// Select the *word* under viewport cell (col, row) — a double-click, the
    /// gesture every terminal answers this way. Alacritty already knows where
    /// a word ends (its `Semantic` selection walks its own word separators),
    /// so this is its answer, not a re-implementation of one.
    pub(crate) fn sel_word(&mut self, col: u16, row: u16) {
        self.sel_at(col, row, SelectionType::Semantic);
    }

    /// Select the whole logical *line* under viewport cell (col, row) — a
    /// triple-click. `Lines` follows a wrapped line to its real end, so a long
    /// command that soft-wrapped comes back as one line and not three.
    pub(crate) fn sel_line(&mut self, col: u16, row: u16) {
        self.sel_at(col, row, SelectionType::Lines);
    }

    /// A selection that is decided by where it starts, not by a drag: anchor
    /// and end are the same point, and the *type* does the widening.
    fn sel_at(&mut self, col: u16, row: u16, ty: SelectionType) {
        let point = self.viewport_point(col, row);
        let mut sel = Selection::new(ty, point, Side::Left);
        sel.update(point, Side::Right);
        self.term.selection = Some(sel);
        self.sel_anchor = Some(Anchor {
            seen: self.sel_end(true),
            ..Anchor::new(point, ty)
        });
    }

    pub(crate) fn sel_clear(&mut self) {
        self.term.selection = None;
        self.sel_anchor = None;
    }

    /// The selected text, or `None` when there's no (non-empty) selection.
    pub(crate) fn sel_text(&self) -> Option<String> {
        self.term.selection_to_string().filter(|s| !s.is_empty())
    }
}

#[cfg(test)]
#[path = "modelsel_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "modelmark_tests.rs"]
mod mark_tests;
