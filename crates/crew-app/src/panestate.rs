//! One answer to "what is this pane doing", for its entry in the nav's PANES
//! list: the state word and the spine's colour both read [`state_of`], so
//! the two never disagree.
//!
//! Every pane kind says it from what it already knows. A terminal is the
//! case that matters most and knows least — no protocol says "an agent is
//! thinking" — so it is working while a command runs and its screen's tail
//! is still moving ([`crate::panegist::Gist::moving`]: a timer ticking, output
//! arriving) or while the program reports progress (OSC 9;4); waiting while
//! [`crate::blocked`] reads a question on a still tail.
use crate::pane::{Pane, PaneContent};

/// What a pane's entry says about it, loudest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum EntryState {
    /// Holding a question, or rang: it needs you.
    Waiting,
    Working,
    /// Its command or agent turn failed.
    Failed,
    /// Its agent finished a turn you have not looked at.
    Done,
    /// Its program exited.
    Exited,
    #[default]
    Idle,
}

impl EntryState {
    /// The word on the entry's first line; `None` for an idle pane, whose
    /// entry says nothing it does not need to.
    pub(crate) fn word(self) -> Option<&'static str> {
        Some(match self {
            EntryState::Waiting => "you",
            EntryState::Working => "working",
            EntryState::Failed => "failed",
            EntryState::Done => "done",
            EntryState::Exited => "exited",
            EntryState::Idle => return None,
        })
    }
}

/// The state of `p` at `now`. A program that says what it is doing (OSC
/// 7501, [`crate::panerecord`]) is believed over every guess below.
pub(crate) fn state_of(p: &Pane, now: u64) -> EntryState {
    if let Some(said) = crate::panerecord::state(p) {
        return said;
    }
    let raised = p.attention.map(|a| a.glyph());
    if crate::blocked::pane_blocked(p, now) || matches!(raised, Some('!' | '⚑' | '?' | '▸')) {
        return EntryState::Waiting;
    }
    if working(p, now) {
        return EntryState::Working;
    }
    match raised {
        Some('✗') => EntryState::Failed,
        Some('✓') => EntryState::Done,
        Some('⊗') => EntryState::Exited,
        _ => EntryState::Idle,
    }
}

/// OSC 9;4 progress stops implying "working" once the pane has seen a 7501
/// report (until a reset): the spec asks it, or 9;4 would speak over a
/// program that has said exactly what it is doing.
fn working(p: &Pane, now: u64) -> bool {
    crate::paneview::pane_working(p)
        || matches!(&p.content, PaneContent::Terminal(t)
            if t.cmd.is_some() && (t.tail.gist.moving(now)
                || (t.pty.progress().is_some() && !t.pty.status().seen())))
}

/// The glyph that leads an entry's second line: what kind of thing runs
/// there. Agent CLIs by the mark they draw for themselves; everything crew
/// draws by its kind. A blocked program's record names what it waits on,
/// and a record's `app` names the program better than its process does.
pub(crate) fn glyph_of(p: &Pane) -> char {
    if let Some((r, app)) = crate::panerecord::of(p) {
        if let Some(k) = r.kind {
            return crate::panerecord::kind_glyph(k);
        }
        if let Some(g) = app.and_then(agent_glyph) {
            return g;
        }
    }
    match &p.content {
        PaneContent::Terminal(t) => match t.cmd.as_deref() {
            Some(cmd) => agent_glyph(cmd).unwrap_or('›'),
            None => '❯',
        },
        PaneContent::Chat(_) | PaneContent::Swarm(_) => '◆',
        PaneContent::Far(_) | PaneContent::Disk(_) => '▤',
        PaneContent::View(_) => '¶',
        PaneContent::Todo(_) => '☐',
        PaneContent::Inbox(_) => '✉',
        PaneContent::Settings(_) => '⚙',
        PaneContent::Usage(_) | PaneContent::Dash(_) => '▦',
    }
}

/// The mark an agent CLI draws for itself.
fn agent_glyph(name: &str) -> Option<char> {
    match name {
        "claude" => Some('✳'),
        "codex" => Some('◎'),
        "gemini" => Some('✦'),
        _ => None,
    }
}

/// The entry's second line: what the pane is doing ([`crate::panegist`] for
/// a terminal running something, its folder for a shell at its prompt and
/// for a viewer, its own one-line glance for everything else crew draws).
/// Read every frame, so nothing here walks a screen or a file.
pub(crate) fn detail_of(p: &Pane) -> Option<String> {
    // A record's own words beat the gist read off the screen.
    if let Some(msg) = crate::panerecord::of(p).and_then(|(r, _)| r.msg.as_deref()) {
        return Some(crate::panerecord::shown(msg)).filter(|m| !m.is_empty());
    }
    match &p.content {
        PaneContent::Terminal(t) => match (&t.cmd, &t.tail.gist.summary) {
            (Some(_), Some(s)) => Some(s.clone()),
            (Some(cmd), None) => Some(cmd.clone()),
            (None, _) => p.dir.as_deref().map(crate::disktile::short_path),
        },
        PaneContent::View(v) => v.path.parent().map(crate::disktile::short_path),
        _ => crate::minpreview::of(p),
    }
}

/// The entry's first line: the pane's name without what runs in it, which
/// its second line says — [`Pane::title_text`]'s folder, for a terminal.
pub(crate) fn name_of(p: &Pane) -> String {
    let title = p.title_text();
    match (&p.name, &p.content) {
        (None, PaneContent::Terminal(t)) => match &t.cmd {
            Some(cmd) => title
                .strip_suffix(&format!(" \u{b7} {cmd}"))
                .map(str::to_string)
                .unwrap_or(title),
            None => title,
        },
        _ => title,
    }
}

#[cfg(test)]
#[path = "panestate_tests.rs"]
mod tests;
