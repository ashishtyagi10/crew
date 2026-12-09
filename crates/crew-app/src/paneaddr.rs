//! Stable pane ids and address lookup (docs/plan/pane-control.md, D2).
//!
//! A pane's position (`p3`) shifts when an earlier pane closes, so a script
//! that saved it would reach the wrong pane. Every pane therefore also gets a
//! `uid` when it is made, from one process-wide counter, never reused while
//! the app runs, and written `pane:N`. Not `%N` (a batch file expands `%1`) and
//! not `#N` (an unquoted `#` starts a shell comment).
use std::sync::atomic::{AtomicU32, Ordering};

use crate::pane::Pane;

/// The prefix of a written uid.
const PREFIX: &str = "pane:";

static NEXT: AtomicU32 = AtomicU32::new(1);

/// A fresh uid: one more than the last, starting at 1, across every window.
pub(crate) fn next_uid() -> u32 {
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// `7` → `pane:7`.
pub(crate) fn format(uid: u32) -> String {
    format!("{PREFIX}{uid}")
}

/// `pane:7` → `Some(7)`; anything else (`pane:`, `pane:x`, `p7`) → `None`.
pub(crate) fn parse(addr: &str) -> Option<u32> {
    let n = addr.strip_prefix(PREFIX)?;
    if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    n.parse().ok()
}

/// What an address names among one window's panes.
#[derive(Debug, PartialEq)]
pub(crate) enum Found {
    One(usize),
    /// More than one pane answers to it, in pane order.
    Many(Vec<usize>),
    Nothing,
}

/// Look `addr` up among one window's panes; see [`find_across`] for the order.
/// Callers decide whether [`Found::Many`] refuses (the `crew pane` verbs) or
/// takes the first (`ask`).
pub(crate) fn find(panes: &[Pane], addr: &str) -> Found {
    let hits = find_across(&[panes], addr);
    match hits.as_slice() {
        [] => Found::Nothing,
        [(_, i)] => Found::One(*i),
        _ => Found::Many(hits.into_iter().map(|(_, i)| i).collect()),
    }
}

/// Look `addr` up across every window (`windows[w]` is window `w`'s panes),
/// returning `(window, pane)` hits from the first kind of match that has any:
/// 1. `pane:N`, an exact uid
/// 2. a `/name` or label, exactly as written
/// 3. a `/name` or label, ignoring case
/// 4. `pN`, a position in the first window
///
/// Each kind searches every window before the next is tried, so an exact
/// label in a second window beats a case-only match in the first.
pub(crate) fn find_across(windows: &[&[Pane]], addr: &str) -> Vec<(usize, usize)> {
    let all = || {
        windows
            .iter()
            .enumerate()
            .flat_map(|(w, ps)| ps.iter().enumerate().map(move |(i, p)| (w, i, p)))
    };
    if let Some(uid) = parse(addr) {
        return all()
            .filter(|(_, _, p)| p.uid == uid)
            .map(|(w, i, _)| (w, i))
            .collect();
    }
    let named = |p: &Pane, eq: &dyn Fn(&str) -> bool| {
        p.name.as_deref().is_some_and(eq) || p.label.as_deref().is_some_and(eq)
    };
    for eq in [
        &(|s: &str| s == addr) as &dyn Fn(&str) -> bool,
        &|s: &str| s.eq_ignore_ascii_case(addr),
    ] {
        let hits: Vec<_> = all()
            .filter(|(_, _, p)| named(p, eq))
            .map(|(w, i, _)| (w, i))
            .collect();
        if !hits.is_empty() {
            return hits;
        }
    }
    let first = windows.first().map_or(0, |ps| ps.len());
    match addr
        .strip_prefix('p')
        .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|n| n.parse::<usize>().ok())
    {
        Some(i) if i < first => vec![(0, i)],
        _ => Vec::new(),
    }
}

#[cfg(test)]
#[path = "paneaddr_tests.rs"]
mod tests;
