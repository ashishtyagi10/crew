//! A selection drag that has left its pane.
//!
//! The pointer rarely stops exactly on the last character: it slips off the
//! card, or it is dragged off on purpose because the text goes on past the
//! screen. A drag used to stop at the last cell it saw inside, so the first
//! came up short and the second was impossible. Now the selection's end is
//! held to the pane's nearest cell wherever the pointer goes, and past the
//! first or last row a terminal scrolls under it, faster the further out:
//! xterm's gesture, and every terminal's since.
//!
//! Only where the selection survives the scrolling: a terminal's lives in the
//! buffer, an edited document's is source bytes ([`crate::viewmouse`]), a
//! transcript's and a read document's are lines of their text
//! ([`crate::panesel`]), while [`crate::gridsel`]'s is made of screen cells.
//! Those lines' rows are not the pane's: over a header, a composer or the
//! heading a document keeps on its first row the pointer has left them.
//!
//! A held pointer sends no events, so the scroll runs on the poll tick. It
//! is function, not decoration: Motion off scrolls the same rows.
use crate::app::CrewApp;
use crate::pane::PaneContent;
use crate::select::Drag;

/// Time between two scrolls while the pointer rests outside, in ms. Also how
/// long it must have been outside before the first: a click that slips over
/// the frame and back scrolls nothing.
const BEAT_MS: u64 = 50;

/// The most rows one beat scrolls: 200 a second.
const MAX_ROWS: i32 = 10;

/// How many rows a beat scrolls with the pointer `out` px past the edge, for
/// rows `ch` px high: one at the edge, one more for each row further.
fn pace(out: f32, ch: f32) -> i32 {
    ((out / ch) as i32).saturating_add(1).min(MAX_ROWS)
}

impl CrewApp {
    /// Find the drag's pane again: another closing or a swap from the
    /// keyboard moves it, and its own closing ends the drag.
    pub(crate) fn seat_drag(&mut self) {
        self.drag = self.drag.and_then(|mut d| {
            d.pane = self.panes.iter().position(|p| p.uid == d.uid)?;
            Some(d)
        });
    }

    /// Where the pointer has the armed drag: the cell of its pane nearest to
    /// it, and the rows a beat should scroll (positive = up, into history;
    /// 0 while it is level with the pane's rows).
    fn drag_reach(&self) -> Option<((u16, u16), i32)> {
        let drag = self.drag?;
        let (x, y, cw, ch) = self.content_px(drag.pane)?;
        let grid = self.panes.get(drag.pane)?.grid;
        let near = |px: f32, n: u16| (px.max(0.0) as u16).min(n.saturating_sub(1));
        let (dx, dy) = (self.cursor.0 - x, self.cursor.1 - y);
        let cell = (near(dx / cw, grid.cols), near(dy / ch, grid.rows));
        let own = self.panes.get(drag.pane)?.own_sel_reach();
        let (top, end) = own.unwrap_or((0, grid.rows));
        // A press can land just under the last row (the card's slack, its
        // bottom rule) and hold still there: that has not left anywhere.
        let floor = ch * f32::from(end.max(drag.anchor.1.saturating_add(1)));
        let roof = ch * f32::from(top);
        let rows = if dy < roof {
            pace(roof - dy, ch)
        } else if dy >= floor {
            -pace(dy - floor, ch)
        } else {
            0
        };
        Some((cell, rows))
    }

    /// On cursor move while a drag is armed: carry the selection to the cell
    /// under the pointer, or the nearest one its pane has.
    pub(crate) fn selection_drag(&mut self) {
        self.seat_drag();
        let (Some(drag), Some((cell, _))) = (self.drag, self.drag_reach()) else {
            return;
        };
        let grid = self.panes[drag.pane].grid;
        // Held to the grid as `cell` is: a press on the slack is not a move.
        let at = (
            drag.at.0.min(grid.cols.saturating_sub(1)),
            drag.at.1.min(grid.rows.saturating_sub(1)),
        );
        if cell != at {
            self.drag_extend(cell);
        }
    }

    /// One poll tick of a held drag, at `now` ms: scroll its pane while
    /// the pointer is above or below it, and keep the selection's end under
    /// the pointer whatever scrolled (this, or the wheel). Returns whether
    /// anything changed: with no drag, at an end of the buffer, or with the
    /// pointer inside a still pane, nothing does.
    pub(crate) fn drag_tick(&mut self, now: u64) -> bool {
        // Another app has the pointer; the release may never reach this one.
        if self.win_focus == Some(false) {
            return false;
        }
        self.seat_drag();
        let (Some(drag), Some((cell, rows))) = (self.drag, self.drag_reach()) else {
            return false;
        };
        let since = now.saturating_sub(drag.beat);
        let due = rows != 0 && drag.beat != 0 && since >= BEAT_MS;
        let Some(off) = self.drag_off(drag.pane) else {
            return false;
        };
        if due && self.drag_room(drag.pane, rows) {
            // Before the rows move: the press was made on this screen.
            if !drag.moved {
                self.drag_extend(cell);
            }
            let pane = &mut self.panes[drag.pane];
            pane.glide.scroll.stop();
            crate::scroll::scroll_pane(pane, rows);
        }
        let off = self.drag_off(drag.pane).unwrap_or(off);
        if let Some(d) = self.drag.as_mut() {
            if due {
                // Not `now`: a beat ends between two ticks, and rounding each
                // one up to the next ran a quarter slow.
                d.beat = now - since % BEAT_MS;
            } else if rows == 0 || d.beat == 0 {
                d.beat = now;
            }
            d.off = off;
        }
        let follow = off != drag.off && self.drag.is_some_and(|d| d.moved);
        if follow {
            self.drag_extend(cell);
        }
        follow
    }

    /// [`CrewApp::drag_scrollback`]'s first, asked on every tick of a held
    /// drag: a transcript answers without being laid out.
    pub(crate) fn drag_off(&self, i: usize) -> Option<usize> {
        match self.panes.get(i)?.chat_selected() {
            Some(c) => Some(c.scroll),
            None => self.drag_scrollback(i).map(|(off, _)| off),
        }
    }

    /// Whether pane `i` has text to scroll to, `rows` as `drag_reach` has it.
    fn drag_room(&self, i: usize, rows: i32) -> bool {
        self.drag_scrollback(i)
            .is_some_and(|(off, history)| if rows > 0 { off < history } else { off > 0 })
    }

    /// `(rows scrolled back, rows of history)` of pane `i`: a terminal, a
    /// document (what is above its last page) being edited or holding the
    /// drag's selection, or a transcript the drag began in.
    pub(crate) fn drag_scrollback(&self, i: usize) -> Option<(usize, usize)> {
        let p = self.panes.get(i)?;
        match &p.content {
            PaneContent::Terminal(t) => Some((t.pty.display_offset(), t.pty.history_lines())),
            PaneContent::View(v) if v.caret.is_some() || v.sel.is_some() => {
                Some(v.scrollback(p.grid.cols, p.grid.rows))
            }
            PaneContent::Chat(c) if c.sel.is_some() => c.sel_scrollback(p.grid),
            _ => None,
        }
    }

    /// A wheel scroll moved the content under a widened drag made of cells:
    /// its press cell no longer holds the word it took, so the drag ends
    /// rather than widen from whatever scrolled under it.
    pub(crate) fn drop_widened_grid_drag(&mut self) {
        let grid = |d: &Drag| {
            // A pane that can say how far back it is holds its own selection.
            d.widened && self.drag_off(d.pane).is_none()
        };
        if self.drag.as_ref().is_some_and(grid) {
            self.drag = None;
        }
    }
}

#[cfg(all(test, unix))]
#[path = "dragscroll_tests.rs"]
mod tests;

#[cfg(all(test, unix))]
#[path = "dragclick_tests.rs"]
mod click_tests;
