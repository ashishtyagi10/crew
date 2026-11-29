//! The trailing `&` that runs a todo the moment it is added.
//!
//! `r` on a row is the deliberate act that starts a run on a todo that
//! already exists; the `&` is for the one being typed. A new `@project` row
//! now queues itself without it ([`super::autoadd`]), so the mark's job is
//! to run when auto-run is `/todo auto off`, and to run an EDITED row; on a
//! new `@project` row it queues like auto-run and also waits up to 20 s for the
//! issue, so the agent gets `Fixes #N`. The
//! spelling is the one every shell taught: a trailing `&` means "start this
//! and give me the prompt back". `fix the flaky test @crew &` is added AND
//! handed off on one Enter. The mark is the draft's last non-blank char, so
//! `a && b`, `R&D` and a URL keep their ampersands.
pub(crate) const MARK: char = '&';

/// The draft without its run mark, and whether one was there.
pub(crate) fn strip(text: &str) -> (&str, bool) {
    match text.trim_end().strip_suffix(MARK) {
        Some(rest) => (rest.trim_end(), true),
        None => (text, false),
    }
}

/// The char index of the mark in `chars` — what the composer tints so the
/// draft says it will run before Enter does.
pub(crate) fn at(chars: &[char]) -> Option<usize> {
    let last = chars.iter().rposition(|c| !c.is_whitespace())?;
    (chars[last] == MARK).then_some(last)
}

#[cfg(test)]
#[path = "runmark_tests.rs"]
mod tests;
