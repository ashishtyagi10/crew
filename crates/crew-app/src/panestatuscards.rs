//! `crew pane status`: a pane's OSC 7501 records as wire cards, in the
//! words and with the cleaning the `status_changed` events use
//! ([`crate::statusnotify`]), so the two never disagree.
use crate::ipc_types::{Reply, StatusCard};
use crate::pane::{Pane, PaneContent};
use crate::paneevents::clean;
use crate::panerecord::{kind_word, shown, state_word};

/// Every record of `p`, by id; none for a pane that is not a terminal.
pub(crate) fn cards(p: &Pane) -> Vec<StatusCard> {
    let PaneContent::Terminal(t) = &p.content else {
        return Vec::new();
    };
    let set = t.pty.status();
    let mut out: Vec<StatusCard> = set
        .iter()
        .map(|(id, r)| {
            let words = |s: &Option<String>| {
                let s = s.as_deref().map(shown).filter(|m| !m.is_empty());
                s.as_deref().map(clean)
            };
            StatusCard {
                id: clean(id),
                state: state_word(r.state).into(),
                kind: r.kind.map(|k| kind_word(k).into()),
                progress: r.progress,
                app: set.app_of(id).map(clean),
                title: words(&r.title),
                msg: words(&r.msg),
            }
        })
        .collect();
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

/// The reply to `PaneAct::Status` for `p`.
pub(crate) fn reply(p: &Pane) -> Reply {
    Reply::Status {
        pane: crate::paneaddr::format(p.uid),
        records: cards(p),
    }
}

#[cfg(test)]
#[path = "panestatuscards_tests.rs"]
mod tests;
