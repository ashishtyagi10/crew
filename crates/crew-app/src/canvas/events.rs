//! `crew pane events` on the app side: every window's panes compared with the
//! memo after each pump and tick, the changes stamped into one ring, and
//! polls answered from it ([`crate::paneevents`]).
use crate::ipc_types::Reply;
use crate::panewatch::View;

use super::Crew;

impl Crew {
    /// Move what changed in any window into the ring: the bells and
    /// notifications each canvas drained, then what the memo sees.
    pub(super) fn observe_panes(&mut self) {
        let ms = crate::chattime::unix_now_ms();
        let mono = crate::anim::now_ms();
        let active = self.active;
        let mut windows: Vec<View> = Vec::with_capacity(self.canvases.len());
        for (w, c) in self.canvases.iter_mut().enumerate() {
            for (uid, kind) in c.pane_notes.drain(..) {
                self.events.push(uid, ms, kind);
            }
            windows.push(View {
                focused: (w == active).then_some(c.focused),
                panes: &mut c.panes,
                runs: &c.runs,
            });
        }
        for (uid, kind) in self.watch.observe(&mut windows, mono) {
            self.events.push(uid, ms, kind);
        }
    }

    /// One poll. A named pane is followed by its uid, so a label that stops
    /// naming it (or the pane closing) does not end the stream.
    pub(super) fn serve_events(
        &mut self,
        after: Option<u64>,
        pane: Option<&str>,
        all: bool,
    ) -> Reply {
        // The first poll needs a live pane, so a typo is not followed forever;
        // later ones follow the uid it resolved to, closed or not.
        let uid = match (pane, after) {
            (None, _) => None,
            (Some(addr), Some(_)) if crate::paneaddr::parse(addr).is_some() => {
                crate::paneaddr::parse(addr)
            }
            (Some(addr), _) => match self.locate(Some(addr)) {
                Ok((w, i)) => Some(self.canvases[w].panes[i].uid),
                Err(no) => return no,
            },
        };
        // Whatever happened since the last tick belongs in this answer.
        self.observe_panes();
        let pane = uid.map(crate::paneaddr::format);
        let s = self.events.since(after, pane.as_deref(), all);
        Reply::PaneEvents {
            pane,
            events: s.events,
            next: s.next,
            dropped: s.dropped,
        }
    }
}
