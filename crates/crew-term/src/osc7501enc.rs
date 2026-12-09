//! Writing one OSC 7501 report: the other half of [`crate::osc7501`], for
//! `crew status` and anything else in crew that speaks the protocol.
//!
//! An encoded report is read back with the same parser the terminal uses
//! before it is handed out, and refused unless it parses to exactly what was
//! asked. The parser drops a bad `app`, an out-of-place `kind` or `progress`
//! without a word, so "it parsed" alone would let a typo through as a report
//! that says less than the caller meant.

use base64::Engine;

use crate::osc7501::{parse, BlockKind, ProgState, Record, Report};

/// `ESC ] 7501 ;` … `ESC \`. The spec allows BEL too; its examples use this.
const HEAD: &str = "\x1b]7501;";
const ST: &str = "\x1b\\";

/// The report that stores `record` under `id` (`""` = the root), or with
/// `None` clears `id` and everything under it (`""` = every record). `Err`
/// says why a terminal would ignore it or keep something else.
pub fn status_report(id: &str, record: Option<&Record>) -> Result<String, String> {
    let mut pairs: Vec<String> = Vec::new();
    if !id.is_empty() {
        pairs.push(format!("id={id}"));
    }
    let Some(r) = record else {
        pairs.push("state=clear".into());
        return checked(&pairs, id, None);
    };
    pairs.push(format!("state={}", state_word(r.state)));
    if let Some(k) = r.kind {
        pairs.push(format!("kind={}", kind_word(k)));
    }
    if let Some(p) = r.progress {
        pairs.push(format!("progress={p}"));
    }
    if let Some(a) = &r.app {
        pairs.push(format!("app={a}"));
    }
    let b64 = base64::engine::general_purpose::STANDARD;
    if let Some(t) = &r.title {
        pairs.push(format!("title={}", b64.encode(t)));
    }
    if let Some(m) = &r.msg {
        pairs.push(format!("msg={}", b64.encode(m)));
    }
    checked(&pairs, id, Some(r))
}

/// Join `pairs` and read them back; the bytes only if they say `want`.
fn checked(pairs: &[String], id: &str, want: Option<&Record>) -> Result<String, String> {
    let body = pairs.join(":");
    let got = parse(body.as_bytes(), ST.len()).ok_or_else(|| ignored(id, want))?;
    let same = match (&got, want) {
        (Report::Set(gid, g), Some(w)) => gid == id && g == w,
        (Report::Clear(gid), None) => gid.as_deref().unwrap_or("") == id,
        _ => false,
    };
    match (same, want) {
        (true, _) => Ok(format!("{HEAD}{body}{ST}")),
        (false, Some(w)) => Err(dropped(w)),
        (false, None) => Err(ignored(id, None)),
    }
}

/// Why the parser discarded the whole report.
fn ignored(id: &str, want: Option<&Record>) -> String {
    let bad_id = !id.is_empty()
        && (id.len() > 128
            || id.split('/').count() > 8
            || id
                .split('/')
                .any(|s| s.is_empty() || s.len() > 32 || !s.bytes().all(segment_byte)));
    if bad_id {
        return format!("id {id:?}: 1-8 segments of 1-32 [A-Za-z0-9_.+-], 128 bytes in all");
    }
    let controls = |s: &Option<String>| {
        s.as_deref()
            .is_some_and(|s| s.chars().any(char::is_control))
    };
    if want.is_some_and(|w| controls(&w.msg) || controls(&w.title)) {
        return "the message or title holds a control character (newline, tab, escape)".into();
    }
    if want.is_some_and(|w| w.msg.as_ref().is_some_and(|m| m.len() > 2048)) {
        return "the message is over 2048 bytes".into();
    }
    if want.is_some_and(|w| w.title.as_ref().is_some_and(|t| t.len() > 192)) {
        return "the title is over 192 bytes".into();
    }
    if want.is_some_and(|w| w.app.as_ref().is_some_and(|a| a.len() > 32)) {
        return "app is over 32 bytes".into();
    }
    "a terminal would ignore this report".into()
}

/// Why a parsed report came back with less than was asked.
fn dropped(w: &Record) -> String {
    if w.kind.is_some() && w.state != ProgState::Blocked {
        return "kind goes only with blocked".into();
    }
    if w.progress.is_some() && !matches!(w.state, ProgState::Working | ProgState::Blocked) {
        return "progress goes only with working or blocked".into();
    }
    if w.progress.is_some_and(|p| p > 100) {
        return "progress is 0 to 100".into();
    }
    if w.app
        .as_ref()
        .is_some_and(|a| a.is_empty() || !a.bytes().all(segment_byte))
    {
        return "app is 1-32 of [A-Za-z0-9_.+-]".into();
    }
    if w.msg.as_ref().is_some_and(String::is_empty)
        || w.title.as_ref().is_some_and(String::is_empty)
    {
        return "an empty message or title is no message; leave it out".into();
    }
    "a terminal would store something other than this report".into()
}

fn segment_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"_.+-".contains(&b)
}

/// The protocol's name for `s`.
pub fn state_word(s: ProgState) -> &'static str {
    match s {
        ProgState::Idle => "idle",
        ProgState::Working => "working",
        ProgState::Done => "done",
        ProgState::Blocked => "blocked",
        ProgState::Error => "error",
    }
}

/// The protocol's name for `k`.
pub fn kind_word(k: BlockKind) -> &'static str {
    match k {
        BlockKind::Permission => "permission",
        BlockKind::Question => "question",
        BlockKind::Auth => "auth",
    }
}

#[cfg(test)]
#[path = "osc7501enc_tests.rs"]
mod tests;
