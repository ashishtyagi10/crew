//! OSC 7501, the Program Status Protocol, as a pure parser of one report.
//!
//! Rex's spec **rev 0.4 (2026-10-10)**, superlogical.com/rex/docs/build/program-status.md:
//!
//! ```text
//! OSC 7501 ; state=blocked:kind=permission:app=terraform:msg=<base64> ST
//! OSC 7501 ; ? ST          feature detection, answered with REPLY
//! ```
//!
//! A report is checked whole before anything is stored: a limit broken, a
//! `msg`/`title` that is not base64 of control-free UTF-8, a missing or
//! unknown `state`, or a malformed `id` discards it. A malformed PAIR is only
//! skipped, except an `id` pair: skipping that one would aim the report at the
//! root record, which the spec forbids. Records and lifetimes are
//! [`crate::progstatus`].

use base64::Engine;

/// The answer to `OSC 7501 ; ?`: the only bytes 7501 ever writes back, and
/// nothing in it comes from a report.
pub(crate) const REPLY: &str =
    "\x1b]7501;?:states=idle,working,done,blocked,error:kinds=permission,question,auth\x1b\\";

/// Longest sequence `ESC ]` through `ST`; `HEAD` is `ESC ] 7501 ;`.
const MAX_SEQ: usize = 4096;
const HEAD: usize = 7;
const MAX_KEY: usize = 16;
const MAX_APP: usize = 32;
const MAX_ID: usize = 128;
const MAX_SEGMENT: usize = 32;
const MAX_DEPTH: usize = 8;
/// `(encoded, decoded)` byte limits.
const MSG: (usize, usize) = (2732, 2048);
const TITLE: (usize, usize) = (256, 192);

const B64: base64::engine::GeneralPurpose = base64::engine::GeneralPurpose::new(
    &base64::alphabet::STANDARD,
    base64::engine::GeneralPurposeConfig::new()
        .with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent),
);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProgState {
    Idle,
    Working,
    Done,
    Blocked,
    Error,
}

/// What a `blocked` program is waiting for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BlockKind {
    /// Approval to do something.
    Permission,
    /// An answer the user must type.
    Question,
    /// A login, token or credential.
    Auth,
}

/// One stored record: exactly the keys of the last report for its id.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Record {
    pub state: ProgState,
    /// Only with `blocked`.
    pub kind: Option<BlockKind>,
    /// `0..=100`, only with `working`/`blocked`; `None` = indeterminate.
    pub progress: Option<u8>,
    /// As sent; [`crate::StatusSet::app_of`] adds the inherited one.
    pub app: Option<String>,
    /// Decoded, control-free text. Untrusted: strip bidi/format characters
    /// before drawing it outside the grid.
    pub title: Option<String>,
    pub msg: Option<String>,
}

/// One accepted report. Ids are `""` for the root record.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Report {
    Query,
    Set(String, Record),
    /// `None`: every record. `Some(id)`: that id and everything under it.
    Clear(Option<String>),
}

/// Parse one body (between `7501;` and the terminator, `term` bytes long).
/// `None` when the report is to be ignored.
pub(crate) fn parse(body: &[u8], term: usize) -> Option<Report> {
    if HEAD + body.len() + term > MAX_SEQ {
        return None;
    }
    let text = String::from_utf8_lossy(body);
    if text.trim() == "?" {
        return Some(Report::Query);
    }
    let mut pairs: Vec<(&str, &str)> = Vec::new();
    for pair in text.split(':') {
        let Some((k, v)) = pair.split_once('=') else {
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        if k.len() > MAX_KEY {
            return None; // a limit, not a malformed pair
        }
        if k.is_empty() || !k.bytes().all(|b| b.is_ascii_lowercase()) {
            continue;
        }
        if !v.bytes().all(value_byte) {
            if k == "id" {
                return None; // never fall back to the root
            }
            continue;
        }
        pairs.retain(|(old, _)| *old != k);
        pairs.push((k, v));
    }
    let get = |key: &str| pairs.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
    let id = match get("id") {
        Some(id) => Some(valid_id(id)?.to_string()),
        None => None,
    };
    let app = get("app");
    if app.is_some_and(|a| a.len() > MAX_APP) {
        return None;
    }
    let msg = text_of(get("msg"), MSG)?;
    let title = text_of(get("title"), TITLE)?;
    let state = match get("state")? {
        "idle" => ProgState::Idle,
        "working" => ProgState::Working,
        "done" => ProgState::Done,
        "blocked" => ProgState::Blocked,
        "error" => ProgState::Error,
        "clear" => return Some(Report::Clear(id)),
        _ => return None,
    };
    let live = matches!(state, ProgState::Working | ProgState::Blocked);
    let kind = match get("kind").filter(|_| state == ProgState::Blocked) {
        Some("permission") => Some(BlockKind::Permission),
        Some("question") => Some(BlockKind::Question),
        Some("auth") => Some(BlockKind::Auth),
        _ => None,
    };
    let progress = get("progress")
        .filter(|p| live && !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|p| p.parse::<u8>().ok())
        .filter(|p| *p <= 100);
    let app = app
        .filter(|a| !a.is_empty() && a.bytes().all(segment_byte))
        .map(str::to_string);
    let record = Record {
        state,
        kind,
        progress,
        app,
        title,
        msg,
    };
    Some(Report::Set(id.unwrap_or_default(), record))
}

fn value_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"_.,+/=-".contains(&b)
}

/// `[A-Za-z0-9_.+-]`, an id segment's and `app`'s character set.
fn segment_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"_.+-".contains(&b)
}

fn valid_id(id: &str) -> Option<&str> {
    let ok = id.len() <= MAX_ID
        && id.split('/').count() <= MAX_DEPTH
        && id
            .split('/')
            .all(|s| (1..=MAX_SEGMENT).contains(&s.len()) && s.bytes().all(segment_byte));
    ok.then_some(id)
}

/// A free-text value: `Some(None)` when absent, `None` when it discards the
/// report (too long, not base64, not UTF-8, or holding a control character).
fn text_of(v: Option<&str>, (enc, dec): (usize, usize)) -> Option<Option<String>> {
    let Some(v) = v.filter(|v| !v.is_empty()) else {
        return Some(None); // absent, or `msg=` with nothing to show
    };
    if v.len() > enc {
        return None;
    }
    let bytes = B64.decode(v).ok()?;
    if bytes.len() > dec {
        return None;
    }
    let s = String::from_utf8(bytes).ok()?;
    (!s.chars().any(char::is_control)).then_some(Some(s))
}

#[cfg(test)]
#[path = "osc7501_tests.rs"]
mod tests;
