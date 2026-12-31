//! The mouse on a transcript: which line of it a cell of the pane is, and
//! what a press, a click run and a drag do to its selection ([`ChatSel`]).
use crate::chat::ChatPane;
use crate::chatbody::CardLine;
use crate::chathold::Laid;
use crate::chatsel::ChatSel;
use crate::chatselend::End;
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

    /// The rows a held drag has not left: the transcript's, and the two a
    /// stream's tail takes under it once it is scrolled back. Those come and
    /// go under a pointer that is held still.
    pub(crate) fn sel_reach(&self, g: Grid) -> Option<(u16, u16)> {
        let (top, rows) = self.sel_rows(g)?;
        let tail = crate::chatplace::grants(self, g.cols, g.rows).tail;
        Some((top, top + rows + tail))
    }

    /// The end nearest `cell` of the grid, `(col, row)`, and whether a line is
    /// drawn there. Past the text's own first or last line it takes the whole
    /// of that line, as an editor does; past the edge of a window the text
    /// goes on beyond, the column the pointer is on, as a terminal does.
    fn sel_end(&self, (col, row): (u16, u16), g: Grid) -> Option<(End, bool)> {
        let (top, rows) = self.sel_rows(g)?;
        let now = crate::chattime::unix_now_ms();
        self.laid_lines(g.cols, now, |l, lines| {
            let window = usize::from(rows);
            let back = l.back(window, self.scroll);
            let start = l.total.saturating_sub(window).saturating_sub(back);
            let end = l.total.min(start + window);
            let first = top + crate::chatplace::top_pad(l.total, rows);
            let at = row.checked_sub(first).map(|n| start + usize::from(n));
            let (line, col) = match at {
                None => (start, if start == 0 { 0 } else { col }),
                Some(at) if at < end => (at - crate::chatglide::slid(l, self.scroll, at), col),
                Some(_) if end == l.total => (end.checked_sub(1)?, g.cols - 1),
                Some(_) => (end - 1, col),
            };
            Some((End::at(l, lines, line, col)?, at.is_some_and(|at| at < end)))
        })
    }

    /// A plain press on `cell`: the mark goes there and the selection goes.
    /// False when the press is not on a line of the transcript.
    pub(crate) fn sel_press(&mut self, cell: (u16, u16), g: Grid) -> bool {
        let from = self.sel_end(cell, g).filter(|(_, on)| *on);
        self.sel = from.map(|(end, _)| ChatSel::mark(end, self.view(), g.cols.into()));
        self.sel.is_some()
    }

    /// The second or third press on `cell`: the word or the line there. On
    /// blank there is none, and the press is a plain one.
    pub(crate) fn sel_run(&mut self, cell: (u16, u16), g: Grid, grain: Grain) -> bool {
        let on = self.sel_press(cell, g);
        self.sel_grain(grain);
        if self.sel_text(g.cols).is_none() {
            self.sel_grain(Grain::Cell);
        }
        on
    }

    fn sel_grain(&mut self, grain: Grain) {
        if let Some(s) = &mut self.sel {
            s.grain = grain;
        }
    }

    /// Whether a Shift press has a mark to extend from. Anywhere on the pane:
    /// off the transcript it extends to the nearest of it, as a drag does.
    pub(crate) fn sel_holds(&self, g: Grid) -> bool {
        self.sel.as_ref().is_some_and(|s| {
            let ends = |l: &Laid<'_>, lines: &[CardLine]| s.ends(l, lines).is_some();
            self.sel_rows(g).is_some() && self.laid_lines(g.cols, 0, ends)
        })
    }

    /// Carry the selection to `cell`, on the transcript or past it.
    pub(crate) fn sel_to(&mut self, cell: (u16, u16), g: Grid) {
        let to = self.sel_end(cell, g).map(|(end, _)| end);
        if let (Some(s), Some(_)) = (&mut self.sel, &to) {
            s.to = to;
        }
    }

    /// The button came up, wherever the pointer is.
    pub(crate) fn sel_release(&mut self, cols: u16) {
        let now = crate::chattime::unix_now_ms();
        if let Some(s) = &self.sel {
            self.sel = self.laid_lines(cols, now, |l, lines| s.let_go(l, lines));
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

#[cfg(all(test, unix))]
#[path = "chatseldrift_tests.rs"]
mod drift_tests;
