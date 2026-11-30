//! The project's own GitHub repo, so a bare `#12` has a meaning. Read from
//! `.git/config` once when the graph opens: a file read, never a `git`
//! process and never the network.
use std::path::{Path, PathBuf};

use super::ghrefs::{digits, pair};

/// `owner/repo` of the project at `base`, or `None` for a tree that is not a
/// git checkout or whose remote is not on GitHub.
pub(crate) fn of(base: &Path) -> Option<String> {
    let text = std::fs::read_to_string(config_path(base)?.join("config")).ok()?;
    from_config(&text)
}

/// The directory holding `config`. In a worktree `.git` is a FILE,
/// `gitdir: <main>/.git/worktrees/<name>`, and that directory's `commondir`
/// leads back to the main `.git` where the remotes are.
fn config_path(base: &Path) -> Option<PathBuf> {
    let dot = base.join(".git");
    if dot.is_dir() {
        return Some(dot);
    }
    let file = std::fs::read_to_string(&dot).ok()?;
    let dir = base.join(file.trim().strip_prefix("gitdir:")?.trim());
    match std::fs::read_to_string(dir.join("commondir")) {
        Ok(c) => Some(dir.join(c.trim())),
        Err(_) => Some(dir),
    }
}

/// The GitHub repo of `origin`, or of the only remote when there is exactly
/// one. Two remotes and no `origin` is a guess nobody should make.
pub(crate) fn from_config(text: &str) -> Option<String> {
    let mut remotes: Vec<(String, String)> = Vec::new();
    let mut cur: Option<String> = None;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            // Section names are case-insensitive in git; subsection names are not.
            let name = line
                .get(..9)
                .filter(|h| h.eq_ignore_ascii_case("[remote \""))
                .and_then(|_| line[9..].strip_suffix("\"]"));
            cur = name.map(str::to_owned);
        } else if let (Some(name), Some((k, v))) = (&cur, line.split_once('=')) {
            // A comment starts at ` #`/` ;` (or a tab before either).
            let cut = v
                .char_indices()
                .find(|&(k, c)| (c == '#' || c == ';') && k > 0 && v[..k].ends_with([' ', '\t']));
            let v = cut.map_or(v, |(k, _)| &v[..k]);
            let v = v.trim().trim_matches('"');
            if k.trim().eq_ignore_ascii_case("url") && !remotes.iter().any(|(n, _)| n == name) {
                remotes.push((name.clone(), v.to_owned()));
            }
        }
    }
    let url = match remotes.as_slice() {
        [(_, u)] => u,
        many => &many.iter().find(|(n, _)| n == "origin")?.1,
    };
    from_url(url)
}

/// `owner/repo` of a github.com remote URL, any of its spellings.
pub(crate) fn from_url(url: &str) -> Option<String> {
    let scheme = url.contains("://");
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let rest = rest.split_once('@').map_or(rest, |(_, r)| r);
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    let path = rest.strip_prefix("github.com")?;
    // `:443/` or `:22/` is a port, not an owner — only with a scheme: in
    // `git@github.com:1234/repo` the digits are an all-digit owner.
    let port = path
        .strip_prefix(':')
        .filter(|_| scheme)
        .map(|p| p.trim_start_matches(|c: char| c.is_ascii_digit()))
        .filter(|p| p.len() + 1 < path.len() && p.starts_with('/'));
    let path = port.unwrap_or(path);
    let path = path.strip_prefix(['/', ':'])?.trim_end_matches('/');
    let (owner, repo) = path.split_once('/')?;
    pair(owner, repo.split('/').next()?)
}

/// Words that make the `#N` after them an issue: "fix #12", "see #3",
/// "PR #40", "#12 and #13". Without one, `#1` is a rank ("the #1 cause"), a
/// step or a colour (`#000000`), and every turn saying "step #2" would be
/// joined to one made-up issue.
const CUES: &[&str] = &[
    "fix", "fixes", "fixed", "close", "closes", "closed", "resolve", "resolves", "resolved", "see",
    "reopen", "reopens", "reopened", "merge", "merges", "merged", "issue", "issues", "pr", "prs",
    "pull", "ref", "refs", "re", "and", "or",
];

/// `own#N` for each bare `#N` in `cs`: at the very start, inside `(#N)` (the
/// merge-title form), or after a cue word; 1–5 digits (six is a grey,
/// `#333333`), no leading zero, not a decimal (`#12.5`). `o/r#5`, `C#` and `&#39;` are not it. First-seen order.
pub(crate) fn bare(cs: &[char], own: &str) -> Vec<String> {
    let mut out = Vec::new();
    for i in (0..cs.len()).filter(|&i| cs[i] == '#') {
        let before = i == 0 || (i > 0 && cs[i - 1] == '(') || cued(cs, i);
        let Some((n, end)) = digits(cs, i + 1).filter(|_| before) else {
            continue;
        };
        let decimal =
            cs.get(end) == Some(&'.') && cs.get(end + 1).is_some_and(char::is_ascii_digit);
        if n.len() <= 5 && !n.starts_with('0') && !decimal {
            out.push(format!("{own}#{n}"));
        }
    }
    out
}

/// Whether the word before the `#` at `i` (whitespace between) is a cue, or
/// the `#` continues a list: "fix #12, #13".
fn cued(cs: &[char], i: usize) -> bool {
    if i < 2 || !cs[i - 1].is_whitespace() {
        return false;
    }
    let mut end = i - 1;
    while end > 0 && cs[end - 1].is_whitespace() {
        end -= 1;
    }
    if end > 0 && cs[end - 1] == ',' {
        let num = (0..end - 1).rev().find(|&k| !cs[k].is_ascii_digit());
        return num.is_some_and(|k| cs[k] == '#' && k + 1 < end - 1);
    }
    // "Fixes: #12" — the colon belongs to the word.
    if end > 0 && cs[end - 1] == ':' {
        end -= 1;
    }
    let start = (0..end)
        .rev()
        .find(|&k| !cs[k].is_alphabetic())
        .map_or(0, |k| k + 1);
    let word: String = cs[start..end].iter().collect::<String>().to_lowercase();
    CUES.contains(&word.as_str())
}

#[cfg(test)]
#[path = "ownrepo_tests.rs"]
mod tests;
