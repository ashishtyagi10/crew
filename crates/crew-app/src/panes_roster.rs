//! Builds the `crew panes` roster from live pane state — the directory an
//! asking agent reads to discover and choose a target. Every pane gets a
//! positional `p{i}` id, its lasting `pane:N` uid, its friendly label, kind, foreground
//! agent, dir, and busy state.
use crate::ipc_types::PaneCard;
use crate::pane::{Pane, PaneContent};
use crate::procname::ProcNames;

/// How a pane in window `w` is addressed. The first window keeps the bare `p{i}` it has always
/// had — every script and every agent that learned the spelling still works — and a second
/// window's panes are `w1p0`, `w1p1`. Positional ids are per-canvas, so without the prefix two
/// windows both answer to `p0` and an ask reaches whichever was asked first.
pub(crate) fn pane_id(window: usize, i: usize) -> String {
    match window {
        0 => format!("p{i}"),
        w => format!("w{w}p{i}"),
    }
}

/// One roster card for pane `i` of window `w`.
pub(crate) fn card_in(w: usize, i: usize, p: &Pane, procnames: &ProcNames) -> PaneCard {
    PaneCard {
        id: pane_id(w, i),
        ..card_for(i, p, procnames)
    }
}

/// The roster's word for what a pane is.
pub(crate) fn kind_of(p: &Pane) -> &'static str {
    match &p.content {
        PaneContent::Terminal(_) => "terminal",
        PaneContent::Chat(_) | PaneContent::Swarm(_) => "swarm",
        PaneContent::Far(_) => "far",
        PaneContent::Todo(_) => "todo",
        PaneContent::Usage(_) => "usage",
        PaneContent::Disk(_) => "disk",
        PaneContent::Dash(_) => "dash",
        PaneContent::Inbox(_) => "inbox",
        _ => "other",
    }
}

/// One roster card for pane `i`.
pub(crate) fn card_for(i: usize, p: &Pane, procnames: &ProcNames) -> PaneCard {
    let (running, busy) = match &p.content {
        PaneContent::Terminal(t) => {
            let cmd = t.pty.foreground_pid().and_then(|pid| procnames.name(pid));
            let busy = cmd.is_some(); // a foreground agent (claude/codex/…) is running
            (cmd, busy)
        }
        PaneContent::Chat(c) => (None, c.is_busy()),
        PaneContent::Inbox(i) => (None, i.busy),
        _ => (None, false),
    };
    let kind = kind_of(p);
    PaneCard {
        id: format!("p{i}"),
        label: p.name.clone().or_else(|| p.label.clone()),
        kind: kind.to_string(),
        running,
        dir: p
            .dir
            .as_ref()
            .and_then(|d| d.file_name())
            .map(|n| n.to_string_lossy().into_owned()),
        busy,
        uid: Some(crate::paneaddr::format(p.uid)),
        state: Some(crate::panewatch::word(crate::panestate::state_of(
            p,
            crate::anim::now_ms(),
        ))),
        tab: None,
        exit: exit_of(p),
    }
}

/// The last command's code: the newest span's, else (a `run` pane, whose
/// own end is hidden from the spans) the run's.
fn exit_of(p: &Pane) -> Option<i32> {
    let PaneContent::Terminal(t) = &p.content else {
        return None;
    };
    t.spans.last_exit().or_else(|| t.pty.run_code().flatten())
}

/// Window `w`'s roster with each pane's tab: its own, or (not yet adopted
/// by one) the tab on screen, as the nav counts it.
pub(crate) fn roster_of(w: usize, app: &crate::app::CrewApp) -> Vec<PaneCard> {
    let mut cards = roster_in(w, &app.panes, &app.procnames);
    for (card, p) in cards.iter_mut().zip(&app.panes) {
        // No tab has id 0, so an unadopted pane falls through as well.
        let tab = app
            .tabs
            .pos(p.tab)
            .or_else(|| app.tabs.pos(app.tabs.active));
        card.tab = tab.map(|k| k + 1);
    }
    cards
}

/// The full roster (tests; the crew reads [`roster_of`]).
#[cfg(test)]
pub(crate) fn roster(panes: &[Pane], procnames: &ProcNames) -> Vec<PaneCard> {
    roster_in(0, panes, procnames)
}

/// The full roster of window `w`.
pub(crate) fn roster_in(w: usize, panes: &[Pane], procnames: &ProcNames) -> Vec<PaneCard> {
    panes
        .iter()
        .enumerate()
        .map(|(i, p)| card_in(w, i, p, procnames))
        .collect()
}

#[cfg(test)]
#[path = "panes_roster_tests.rs"]
mod tests;
