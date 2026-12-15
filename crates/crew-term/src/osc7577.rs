//! OSC 7577, Rex's Program Resume Protocol (spec rev 0.6, 2026-12-01; plan:
//! docs/plan/resume-and-agent-skill.md, part A): a program in a pane tells
//! crew how to start it again after a restart.
//!
//! `ESC ] 7577 ; pid=P:time=T:argv=B64,B64…[:cwd=B64]:mac=HEX ST`, or
//! `clear=1` in place of `argv`. This file is the pure check of one body;
//! the records live on the pane ([`crate::ResumeRecord`]).
//!
//! The order is the spec's, and it matters:
//! 1. **Ignore** (nothing changes) a body that is `?`, has no final 64-hex
//!    `mac`, whose `mac` is wrong, or whose `time` is missing, more than 60 s
//!    from now, or older than the last report accepted for that `pid`. A
//!    program without the token can therefore never touch a record.
//! 2. Only then parse strictly. Any error **rejects** the report, which
//!    removes the owner's record: a signed report that no longer parses
//!    means the program's resume command changed.
use base64::Engine as _;
use sha2::{Digest, Sha256};

/// How far `time` may be from now, either way, in seconds.
const WINDOW: u64 = 60;
/// The most argv elements crew takes (the spec's minimum).
pub(crate) const MAX_ARGV: usize = 64;
/// Keys crew implements: a `need` naming any other rejects.
pub(crate) const KNOWN: &[&str] = &["pid", "time", "argv", "cwd", "clear", "need", "mac"];

/// A signed request to resume a program (not yet trusted: rules decide, A5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResumeRecord {
    /// The owner: the process whose exit ends the record.
    pub pid: u32,
    /// When the program made the report, seconds since the epoch.
    pub time: u64,
    /// The command line to run, first element a bare name or absolute path.
    pub argv: Vec<String>,
    /// The folder to run it in, an absolute path, when the program said.
    pub cwd: Option<String>,
}

/// What one body means.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Unsigned, stale or not a report: change nothing.
    Ignore,
    /// Signed but malformed: drop this owner's record (`None`: no owner).
    /// Its `time` still counts, so an older report cannot be replayed after.
    Reject { owner: Option<u32>, time: u64 },
    /// Store (or replace) the owner's record.
    Set(ResumeRecord),
    /// Remove the owner's record.
    Clear { pid: u32, time: u64 },
}

/// The spec's `mac`: sha256 of the signed bytes, `:`, then the token, as
/// lowercase hex. Not HMAC.
pub(crate) fn mac(signed: &[u8], token: &str) -> String {
    let mut h = Sha256::new();
    h.update(signed);
    h.update(b":");
    h.update(token.as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Equal without an early exit, so timing says nothing about the prefix.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

/// `[1-9][0-9]*`, as the spec spells pid and time.
pub(crate) fn number<T: std::str::FromStr>(v: &str) -> Option<T> {
    let ok = v.bytes().next().is_some_and(|b| b != b'0') && v.bytes().all(|b| b.is_ascii_digit());
    ok.then(|| v.parse().ok()).flatten()
}

/// The first value of `key` in the signed part, read leniently: the time
/// check runs before the strict parse.
fn first<'a>(signed: &'a str, key: &str) -> Option<&'a str> {
    signed
        .split(':')
        .find_map(|p| p.strip_prefix(key)?.strip_prefix('='))
}

/// Check one body. `last` gives the time of the last report accepted for a
/// pid; `windows` picks the path rules (the spec's paths are the host's).
pub(crate) fn check(
    body: &[u8],
    token: &str,
    now: u64,
    last: impl Fn(u32) -> Option<u64>,
    windows: bool,
) -> Verdict {
    let Some(at) = body.windows(5).rposition(|w| w == b":mac=") else {
        return Verdict::Ignore;
    };
    let (signed, given) = (&body[..at], &body[at + 5..]);
    let hex = |b: &u8| b.is_ascii_digit() || (b'a'..=b'f').contains(b);
    if given.len() != 64 || !given.iter().all(hex) || !same(mac(signed, token).as_bytes(), given) {
        return Verdict::Ignore;
    }
    let Ok(signed) = std::str::from_utf8(signed) else {
        return Verdict::Ignore; // not the spec's charset, so no time to read
    };
    let Some(time) = first(signed, "time").and_then(number::<u64>) else {
        return Verdict::Ignore;
    };
    if now.abs_diff(time) > WINDOW {
        return Verdict::Ignore;
    }
    let owner = first(signed, "pid").and_then(number::<u32>);
    if owner.and_then(&last).is_some_and(|t| time < t) {
        return Verdict::Ignore;
    }
    crate::osc7577parse::strict(signed, time, windows).unwrap_or(Verdict::Reject { owner, time })
}

/// Decode one base64 element: the standard alphabet, padding optional but
/// right when present; UTF-8 with no control character (C0, DEL, C1).
pub(crate) fn decode(v: &str) -> Option<String> {
    use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD};
    let engine = if v.contains('=') {
        STANDARD
    } else {
        STANDARD_NO_PAD
    };
    let text = String::from_utf8(engine.decode(v).ok()?).ok()?;
    (!text.chars().any(char::is_control)).then_some(text)
}

#[cfg(test)]
#[path = "osc7577_tests.rs"]
mod tests;
