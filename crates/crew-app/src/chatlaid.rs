//! One layout of the transcript, for everything that asks where a line is:
//! the window ([`crate::chathold`]) and the selection ([`crate::chatsel`]).
use std::ops::Range;

use crate::chat::ChatPane;
use crate::chatbody::CardLine;
use crate::chatlayout::Message;
use crate::chatmsgs::View;

/// One layout of the transcript: `total` lines, card `i` on `spans[i]`, as
/// `card_lines_spanned` built them at `cols` and `now`.
pub(crate) struct Laid<'a> {
    pub(crate) messages: &'a [&'a Message],
    pub(crate) spans: &'a [Range<usize>],
    pub(crate) total: usize,
    pub(crate) view: View<'a>,
    pub(crate) cols: usize,
    pub(crate) now: u64,
}

impl ChatPane {
    /// Run `f` on the transcript as it is laid out at `cols`, at `now`.
    pub(crate) fn laid<T>(&self, cols: u16, now: u64, f: impl FnOnce(&Laid<'_>) -> T) -> T {
        self.laid_lines(cols, now, |l, _| f(l))
    }

    /// [`ChatPane::laid`], with the lines themselves.
    pub(crate) fn laid_lines<T>(
        &self,
        cols: u16,
        now: u64,
        f: impl FnOnce(&Laid<'_>, &[CardLine]) -> T,
    ) -> T {
        let (messages, view) = (self.visible_messages(), self.view());
        let cols = usize::from(cols.max(1));
        let (lines, spans) = crate::chatmsgs::card_lines_spanned(&messages, cols, now, view);
        let laid = Laid {
            messages: &messages,
            spans: &spans,
            total: lines.len(),
            view,
            cols,
            now,
        };
        f(&laid, &lines)
    }
}
