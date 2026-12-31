//! Where a scrolled-back transcript is being read.
//!
//! [`ChatPane::scroll`] counts lines up from the live bottom, and the bottom
//! moves: every line that landed pushed the text under the reader's eye up a
//! row, and a stream starting out of view took two more for its tail. So a
//! pane that is scrolled back also remembers the line at the top of its
//! window ([`Hold`]), and the window starts there until it is scrolled again.
//!
//! The line is named by its card, not by how much the transcript grew: a
//! reply that settles takes its tool block from under it to above it, and
//! parallel cards change places, with no growth to count.
//!
//! [`Laid::back`] is the one answer to "how far back is the window": the draw
//! (`chatglide::place`), the click (`chatfold::hit_line`), the find wash and
//! the border thumb all ask it. At the live bottom it is 0 and looks nothing up.
use std::ops::Range;

use crate::chat::ChatPane;
use crate::chatflow::stream_key;
pub(crate) use crate::chatlaid::Laid;
use crate::chatlayout::Message;

/// Which line of its card the top one is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    /// Lines past the card's first, among the thought and the tool block
    /// above its header; negative in the gap over the card.
    Lead(isize),
    /// Lines past the header.
    Body(usize),
    /// Lines past the last card's end, whichever that is by now: the blocks
    /// no card seats stand after them all.
    After(usize),
}

/// The line at the top of a scrolled-back window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Hold {
    /// The card: its sender ([`stream_key`]) and stamp...
    pub(crate) who: String,
    pub(crate) ts: String,
    /// ...and where it stood, to tell apart cards that share both.
    pub(crate) at: usize,
    line: Line,
}

impl Hold {
    /// Whether the line is its card's header.
    pub(crate) fn is_header(&self) -> bool {
        self.line == Line::Body(0)
    }

    /// The streaming card of `who` stamped `was` settled as `ts`.
    pub(crate) fn settled(&mut self, who: &str, was: &str, ts: &str) {
        if self.who == who && self.ts == was {
            self.ts = ts.to_string();
        }
    }
}

impl Laid<'_> {
    /// Lines between the live bottom and the bottom of a `budget`-row window
    /// on a pane scrolled `scroll` lines back.
    pub(crate) fn back(&self, budget: usize, scroll: usize) -> usize {
        let last = self.total.saturating_sub(budget);
        let held = (scroll > 0).then_some(self.view.hold).flatten();
        match held.and_then(|h| self.start_of(h)) {
            Some(start) => last - start.min(last),
            None => scroll.min(last),
        }
    }

    /// The line card `i`'s header is on.
    fn head(&self, i: usize) -> usize {
        let m = self.messages[i];
        let streaming = i >= self.view.streaming_from;
        let lead = crate::chatthoughtseat::lead(self.view, m, streaming, self.now, self.cols);
        self.spans[i].start + lead.len()
    }

    fn start_of(&self, h: &Hold) -> Option<usize> {
        // With no card at all there is nothing to stand in for it.
        self.spans.first()?;
        Some(self.line_of(h).unwrap_or_else(|| self.heir(h)))
    }

    /// The lines `h`'s may be found among: its card's, or those past the last
    /// card for as long as that is the one it was taken under.
    pub(crate) fn home(&self, h: &Hold) -> Option<Range<usize>> {
        let i = self.card_of(h)?;
        match h.line {
            Line::After(_) if i + 1 < self.spans.len() => None,
            Line::After(_) => Some(self.spans[i].end..self.total),
            _ => Some(self.spans[i].clone()),
        }
    }

    /// The line `h` names, `None` when its card is gone.
    pub(crate) fn line_of(&self, h: &Hold) -> Option<usize> {
        if let Line::After(n) = h.line {
            return self.spans.last().map(|s| s.end + n);
        }
        let i = self.card_of(h)?;
        let span = &self.spans[i];
        Some(match h.line {
            Line::Lead(n) => span.start.saturating_add_signed(n),
            // A card that folded or rewrapped may be shorter than it was.
            Line::Body(n) | Line::After(n) => (self.head(i) + n).min(span.end.saturating_sub(1)),
        })
    }

    /// The card is gone: the transcript's cap folded it away, `Esc` dropped it
    /// half said, or a note was withdrawn. The first card from its time on
    /// (one with no stamp, from its place on) stands in for it, and with none
    /// there yet that is the live bottom.
    fn heir(&self, h: &Hold) -> usize {
        let later = |was: u64| {
            let from = |m: &&Message| m.ts.parse::<u64>().is_ok_and(|t| t >= was);
            self.messages.iter().position(from)
        };
        let i = h.ts.parse().map_or(Some(h.at), later);
        let span = i.and_then(|i| self.spans.get(i));
        span.map_or(self.total, |s| s.start)
    }

    /// The hold that keeps line `start` at the top.
    pub(crate) fn hold(&self, start: usize) -> Option<Hold> {
        let last = self.spans.len().checked_sub(1)?;
        let i = self.spans.iter().position(|s| s.end > start);
        let at = i.unwrap_or(last);
        let line = match i {
            None => Line::After(start - self.spans[at].end),
            Some(_) => match start.checked_sub(self.head(at)) {
                Some(n) => Line::Body(n),
                None => Line::Lead(start as isize - self.spans[at].start as isize),
            },
        };
        let m = self.messages[at];
        Some(Hold {
            who: stream_key(&m.sender).to_string(),
            ts: m.ts.clone(),
            at,
            line,
        })
    }
}

impl ChatPane {
    /// Scroll the card view `delta` lines back from what is drawn now, and
    /// hold the line that lands on top. `budget` is the message area's rows.
    pub(crate) fn scroll_held(&mut self, delta: i32, cols: u16, budget: usize) {
        // The draw's own clock: a card still typing is shorter on screen
        // than its text, and the step is from where the reader sees it.
        self.hold_at(delta, cols, budget, crate::chattime::unix_now_ms());
    }

    /// Hold the window where [`ChatPane::scroll`] was just put by hand, by a
    /// count of the whole text (clock 0).
    pub(crate) fn hold_here(&mut self, cols: u16, budget: usize) {
        self.hold = None;
        self.hold_at(0, cols, budget, 0);
    }

    fn hold_at(&mut self, delta: i32, cols: u16, budget: usize, now: u64) {
        (self.scroll, self.hold) = self.laid(cols, now, |l| {
            let last = l.total.saturating_sub(budget);
            let next = l.back(budget, self.scroll) as i64 + i64::from(delta);
            let back = next.clamp(0, last as i64) as usize;
            (back, (back > 0).then(|| l.hold(last - back)).flatten())
        });
    }

    /// `sender`'s streaming card settled as the message stamped `ts`: a
    /// reader inside it is inside that one now.
    pub(crate) fn hold_settled(&mut self, sender: &str, ts: &str) {
        let who = stream_key(sender);
        let live = self.streaming.iter().find(|m| stream_key(&m.sender) == who);
        let Some(m) = live else { return };
        if let Some(h) = &mut self.hold {
            h.settled(who, &m.ts, ts);
        }
        if let Some(s) = &mut self.sel {
            s.settled(who, &m.ts, ts);
        }
    }
}

#[cfg(test)]
#[path = "chathold_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "chatholdedge_tests.rs"]
mod edge_tests;

#[cfg(test)]
#[path = "chatholdgone_tests.rs"]
mod gone_tests;
