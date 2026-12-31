//! The mouse on a transcript: which line of it a cell of the pane is, and
//! what a press, a click run and a drag do to its selection ([`ChatSel`]).
use crate::chat::ChatPane;
use crate::chatsel::{ChatSel, End};
use crate::gridmark::Grain;

/// A pane's size in cells.
type Grid = crew_term::GridSize;

impl ChatPane {
    /// The rows the transcript is drawn on, `(first, how many)`: `None` where
    /// a press selects by cells, in a pane too short for cards or under a
    /// popup, whose rows are its own.
    pub(crate) fn sel_rows(&self, g: Grid) -> Option<(u16, u16)> {
        let popup = self.histsearch.is_some() || self.find.is_some();
        let popup = popup || self.palette.is_some() || self.mention.is_some();
        let grants = crate::chatplace::grants(self, g.cols, g.rows);
        let some = grants.top > 0 && grants.msg > 0 && !self.visible_messages().is_empty();
        (some && !popup && g.cols > 0).then_some((grants.top, grants.msg))
    }

    /// The end nearest `cell` of the grid, `(col, row)`. Past the text's own
    /// first or last line it takes the whole of that line, as an editor does;
    /// past the edge of a window the text goes on beyond, the column the
    /// pointer is on, as a terminal does.
    fn sel_end(&self, (col, row): (u16, u16), g: Grid) -> Option<End> {
        let (top, rows) = self.sel_rows(g)?;
        let now = crate::chattime::unix_now_ms();
        self.laid(g.cols, now, |l| {
            let window = usize::from(rows);
            let back = l.back(window, self.scroll);
            let start = l.total.saturating_sub(window).saturating_sub(back);
            let end = l.total.min(start + window);
            let first = top + crate::chatplace::top_pad(l.total, rows);
            let (line, col) = match row.checked_sub(first).map(|n| start + usize::from(n)) {
                None => (start, if start == 0 { 0 } else { col }),
                Some(at) if at < end => (at, col),
                Some(_) if end == l.total => (end.checked_sub(1)?, g.cols - 1),
                Some(_) => (end - 1, col),
            };
            Some(End(l.hold(line)?, col))
        })
    }

    /// A plain press on `cell`: the mark goes there and the selection goes.
    /// False when the press is not on the transcript.
    pub(crate) fn sel_press(&mut self, cell: (u16, u16), g: Grid) -> bool {
        let on = |(top, rows): &(u16, u16)| (*top..top + rows).contains(&cell.1);
        self.sel = self.sel_rows(g).filter(on).and_then(|_| {
            let from = self.sel_end(cell, g)?;
            Some(ChatSel::mark(from, self.view(), g.cols.into()))
        });
        self.sel.is_some()
    }

    /// The second or third press on `cell`: the word or the line there.
    pub(crate) fn sel_run(&mut self, cell: (u16, u16), g: Grid, grain: Grain) -> bool {
        let on = self.sel_press(cell, g);
        if let Some(s) = &mut self.sel {
            s.grain = grain;
        }
        on
    }

    /// Whether a Shift press on `cell` has a mark to extend from.
    pub(crate) fn sel_holds(&self, cell: (u16, u16), g: Grid) -> bool {
        let on = |(top, rows): (u16, u16)| (top..top + rows).contains(&cell.1);
        self.sel.as_ref().is_some_and(|s| {
            self.sel_rows(g).is_some_and(on) && self.laid(g.cols, 0, |l| s.ends(l).is_some())
        })
    }

    /// Carry the selection to `cell`, on the transcript or past it.
    pub(crate) fn sel_to(&mut self, cell: (u16, u16), g: Grid) {
        let to = self.sel_end(cell, g);
        if let (Some(s), Some(_)) = (&mut self.sel, &to) {
            s.to = to;
        }
    }

    /// `(rows scrolled back, rows of history)`, for a drag past the edge.
    pub(crate) fn sel_scrollback(&self, g: Grid) -> Option<(usize, usize)> {
        let window = usize::from(self.sel_rows(g)?.1);
        let last = self.laid(g.cols, 0, |l| l.total.saturating_sub(window));
        Some((self.scroll, last))
    }

    /// The selected text, whatever of it is on screen.
    pub(crate) fn sel_text(&self, cols: u16) -> Option<String> {
        let s = self.sel.as_ref()?;
        let now = crate::chattime::unix_now_ms();
        self.laid_lines(cols, now, |l, lines| s.text(l, lines))
    }
}

impl crate::pane::Pane {
    /// The chat whose transcript holds this pane's mark or selection.
    pub(crate) fn chat_selected(&self) -> Option<&ChatPane> {
        match &self.content {
            crate::pane::PaneContent::Chat(c) if c.sel.is_some() => Some(c),
            _ => None,
        }
    }
}

#[cfg(all(test, unix))]
#[path = "chatsel_tests.rs"]
mod tests;

#[cfg(all(test, unix))]
#[path = "chatseledge_tests.rs"]
mod edge_tests;
