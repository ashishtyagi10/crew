//! The pane card and its nav entry say autopilot is on (plan D1, D7): `auto`,
//! with how many times it has answered there, or `auto paused` in the bell
//! colour once it stopped for a reason you must read.
//!
//! Published by the 1 Hz tick and read by the frame, keyed by the pane's
//! lasting uid and kept off `Pane` for the reason `bellring` is: every pane
//! literal in the tests would otherwise grow a field.
use std::cell::RefCell;

/// What a card shows for its autopilot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Badge {
    pub(crate) answers: usize,
    pub(crate) paused: bool,
}

impl Badge {
    /// The border's words.
    pub(crate) fn text(&self) -> String {
        match (self.paused, self.answers) {
            (true, _) => "auto paused".into(),
            (false, 0) => "auto".into(),
            (false, n) => format!("auto {n}"),
        }
    }

    /// The words' colour: the bell's once paused, which you must read.
    pub(crate) fn fg(&self) -> (u8, u8, u8) {
        match self.paused {
            true => crew_theme::theme().bell,
            false => crate::palette::accent(),
        }
    }
}

thread_local! {
    static BADGES: RefCell<Vec<(u32, Badge)>> = const { RefCell::new(Vec::new()) };
}

/// Replace the badges of the panes `owned` (one window's) with `now`'s,
/// leaving every other window's alone: a pane whose autopilot went off loses
/// its badge on the same tick. Returns whether any card changed.
pub(crate) fn publish(owned: &[u32], now: Vec<(u32, Badge)>) -> bool {
    BADGES.with_borrow_mut(|v| {
        let before = v.clone();
        v.retain(|(u, _)| !owned.contains(u));
        v.extend(now);
        v.sort_by_key(|(u, _)| *u);
        *v != before
    })
}

impl crate::app::CrewApp {
    /// Publish this window's badges from its autopilots as they stand.
    pub(crate) fn autopilot_badges(&self) -> bool {
        let owned: Vec<u32> = self.panes.iter().map(|p| p.uid).collect();
        let now = self.autopilot.panes.iter().map(|(&uid, ap)| {
            let (answers, paused) = (ap.log.answers, ap.paused.is_some());
            (uid, Badge { answers, paused })
        });
        publish(&owned, now.collect())
    }
}

/// Pane `uid`'s badge, if its autopilot is on.
pub(crate) fn of(uid: u32) -> Option<Badge> {
    BADGES.with_borrow(|v| v.iter().find(|(u, _)| *u == uid).map(|(_, b)| b.clone()))
}

/// A pane's one-line nav row (no room there for a count): its title, led
/// by `auto` while its autopilot is on.
pub(crate) fn row_title(uid: u32, title: String) -> String {
    match of(uid) {
        Some(_) => format!("auto \u{b7} {title}"),
        None => title,
    }
}
