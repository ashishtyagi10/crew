//! The colours a pane's nav card gives its state (split from
//! [`crate::navpanecard`] for the line cap).
use crate::panestate::EntryState;

/// The spine's colour for `state`: the bell's when it needs you or failed,
/// else the accent for the focused card.
pub(crate) fn spine(state: EntryState, focused: bool) -> (u8, u8, u8) {
    let t = crew_theme::theme();
    match state {
        EntryState::Waiting | EntryState::Failed => t.bell,
        _ if focused => crate::palette::accent(),
        EntryState::Working => crate::palette::accent(),
        EntryState::Done => t.activity,
        EntryState::Exited | EntryState::Idle => t.border_normal,
    }
}

/// The state word's colour: the spine's, but never the quiet border —
/// a word is text and keeps a text colour's contrast.
pub(crate) fn word_fg(state: EntryState) -> (u8, u8, u8) {
    let t = crew_theme::theme();
    match state {
        EntryState::Waiting | EntryState::Failed => t.bell,
        EntryState::Working => crate::palette::accent(),
        EntryState::Done => t.activity,
        EntryState::Exited | EntryState::Idle => t.text_muted,
    }
}
