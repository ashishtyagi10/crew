//! A terminal pane's OSC 7501 program status records, as the rest of crew
//! reads them (docs/plan/pane-control.md, Part 2). The records come from
//! crew-term ([`crew_term::StatusSet`]); this says which one speaks for the
//! pane, and how its words are drawn and named.
//!
//! One record speaks for a pane: the strongest, blocked > error > working >
//! done > idle. When there is one, it beats every heuristic: both
//! [`crate::panestate::state_of`] and [`crate::blocked::pane_blocked`] read
//! it, so the nav card, auto-focus, `Cmd+.` and the glance agree.
use crate::pane::{Pane, PaneContent};
use crate::panestate::EntryState;
use crew_term::{BlockKind, ProgState, Record};

fn rank(s: ProgState) -> u8 {
    match s {
        ProgState::Blocked => 4,
        ProgState::Error => 3,
        ProgState::Working => 2,
        ProgState::Done => 1,
        ProgState::Idle => 0,
    }
}

/// The record that speaks for `p`, with its app (inherited when it sent none).
pub(crate) fn of(p: &Pane) -> Option<(&Record, Option<&str>)> {
    let PaneContent::Terminal(t) = &p.content else {
        return None;
    };
    let set = t.pty.status();
    let (id, r) = set.iter().max_by_key(|(_, r)| rank(r.state))?;
    Some((r, set.app_of(id)))
}

/// What the record says about the pane, when it has one.
pub(crate) fn state(p: &Pane) -> Option<EntryState> {
    Some(match of(p)?.0.state {
        ProgState::Blocked => EntryState::Waiting,
        ProgState::Working => EntryState::Working,
        ProgState::Error => EntryState::Failed,
        ProgState::Done => EntryState::Done,
        ProgState::Idle => EntryState::Idle,
    })
}

/// Whether the record says the program waits for you; `None` with no
/// record, when the screen read ([`crate::blocked`]) decides.
pub(crate) fn blocked(p: &Pane) -> Option<bool> {
    of(p).map(|(r, _)| r.state == ProgState::Blocked)
}

/// The glyph for what a blocked program waits on.
pub(crate) fn kind_glyph(k: BlockKind) -> char {
    match k {
        BlockKind::Permission => '⚑',
        BlockKind::Question => '?',
        BlockKind::Auth => '!',
    }
}

/// A state's and a kind's names on the wire, as the spec spells them.
pub(crate) use crew_term::{kind_word, state_word};

/// `msg` as one drawable line: a program's text, so bidi overrides and
/// invisible format characters go (they could make the card say something
/// other than what the bytes say), and line breaks become spaces.
pub(crate) fn shown(msg: &str) -> String {
    msg.chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !c.is_control() && !invisible(*c))
        .collect::<String>()
        .trim()
        .to_string()
}

/// Bidi controls and zero-width format characters (Unicode `Cf`, the ones
/// a terminal font draws as nothing).
fn invisible(c: char) -> bool {
    matches!(c,
        '\u{00AD}' | '\u{061C}' | '\u{180E}'
        | '\u{200B}'..='\u{200F}'
        | '\u{202A}'..='\u{202E}'
        | '\u{2060}'..='\u{206F}'
        | '\u{FEFF}'
        | '\u{FFF9}'..='\u{FFFB}'
        | '\u{E0000}'..='\u{E007F}')
}

/// The user came back to the focused pane and pressed a key: its `done`
/// and `error` records have been seen. Typing in the input bar is not
/// coming back to the pane.
pub(crate) fn acknowledge(app: &mut crate::app::CrewApp) {
    if app.input.focused {
        return;
    }
    if let Some(PaneContent::Terminal(t)) = app.panes.get_mut(app.focused).map(|p| &mut p.content) {
        t.pty.status_acknowledge();
    }
}

#[cfg(test)]
#[path = "panerecord_tests.rs"]
pub(crate) mod tests;
