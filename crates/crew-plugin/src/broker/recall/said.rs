//! What was last SAID about an issue: "Fixes #12", "closed o/r#12", "#12 is
//! merged". Worked out when the `Known:` line is built from the turns joined
//! to the issue, so nothing is stored and an old graph has it too. It is what
//! people said, not what GitHub says, hence "said"; the newest turn wins, so a
//! later "reopened" supersedes an earlier "closed". Only the kept text is read
//! (an answer is kept clipped to 400 chars), so a status said past that is
//! missed and an older one can still show.
use crate::broker::recall::block::ago;
use crate::broker::recall::graph::Graph;
use crate::broker::recall::node::{Kind, NodeId};

/// Words that may sit between the status word and the reference.
const FILLER: &[&str] = &["pr", "issue", "pull", "request"];

/// The canonical word for a status word, any inflection.
fn canon(w: &str) -> Option<&'static str> {
    Some(match w {
        "fix" | "fixes" | "fixed" => "fixed",
        "close" | "closes" | "closed" => "closed",
        "resolve" | "resolves" | "resolved" => "resolved",
        "merge" | "merges" | "merged" => "merged",
        "reopen" | "reopens" | "reopened" => "reopened",
        "opened" => "opened", // not "open": "an open issue #12" is no event
        _ => return None,
    })
}

/// `said closed 2d ago` for the newest turn of `issue` that used a status
/// word next to it, or `None` when none did.
pub(super) fn of(g: &Graph, issue: NodeId, now_ms: u64) -> Option<String> {
    let key = g.node(issue)?.key.to_lowercase();
    let (repo, n) = key.split_once('#')?;
    let own = g
        .own
        .as_deref()
        .is_some_and(|o| o.eq_ignore_ascii_case(repo));
    g.neighbors(issue)
        .filter_map(|(t, _)| g.node(t).filter(|t| t.kind == Kind::Turn))
        .filter_map(|t| status(&t.text, repo, n, own).map(|w| (t.last_ms, w)))
        .max_by_key(|(ms, _)| *ms)
        .map(|(ms, w)| format!("said {w} {}", ago(ms, now_ms)))
}

/// The status word `text` puts next to issue `repo#n` (the last one in the
/// text); `own` lets a bare `#n` mean it.
pub(super) fn status(text: &str, repo: &str, n: &str, own: bool) -> Option<&'static str> {
    let t = text.to_lowercase();
    let mut pats = vec![
        format!("{repo}#{n}"),
        format!("{repo}/issues/{n}"),
        format!("{repo}/pull/{n}"),
    ];
    if own {
        pats.push(format!("#{n}"));
    }
    let mut found: Vec<(usize, &'static str)> = Vec::new();
    for p in &pats {
        for (at, _) in t.match_indices(p.as_str()) {
            let end = at + p.len();
            if t[end..].chars().next().is_some_and(char::is_alphanumeric) {
                continue;
            }
            found.extend(near(&t, at, end).map(|w| (at, w)));
        }
    }
    found.into_iter().max_by_key(|f| f.0).map(|f| f.1)
}

/// "not fixed #12", "isn't closed #12", "never merged #12".
fn negated(before: &str) -> bool {
    let w = before.split_whitespace().next_back().unwrap_or("");
    matches!(w, "not" | "never" | "no") || w.ends_with("n't") || w.ends_with("n’t")
}

/// The status word right before the reference at `at..end`, or right after
/// as "is/was <word>".
fn near(t: &str, at: usize, end: usize) -> Option<&'static str> {
    let mut before = t[..at].trim_end_matches(|c: char| c.is_whitespace() || c == '/');
    for host in ["www.github.com", "github.com"] {
        if let Some(s) = before.strip_suffix(host) {
            let s = s.trim_end_matches('/').trim_end_matches(':');
            let s = s
                .strip_suffix("https")
                .or(s.strip_suffix("http"))
                .unwrap_or(s);
            before = s.trim_end();
        }
    }
    for _ in 0..3 {
        let b = before.trim_end_matches(':');
        // By char: the non-letter before the word may be `—` or `“`.
        let cut = b
            .char_indices()
            .rev()
            .find(|(_, c)| !c.is_alphabetic())
            .map_or(0, |(k, c)| k + c.len_utf8());
        let word = &b[cut..];
        if let Some(w) = canon(word) {
            return (!negated(&b[..cut])).then_some(w);
        }
        if !FILLER.contains(&word) {
            break;
        }
        before = b[..cut].trim_end();
    }
    let mut after = t[end..]
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphabetic()));
    match (after.next(), after.next()) {
        (Some("is" | "was"), Some(w)) => canon(w),
        _ => None,
    }
}

#[cfg(test)]
#[path = "said_tests.rs"]
mod tests;
