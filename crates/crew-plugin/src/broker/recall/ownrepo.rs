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
            let name = line
                .strip_prefix("[remote \"")
                .and_then(|r| r.strip_suffix("\"]"));
            cur = name.map(str::to_owned);
        } else if let (Some(name), Some((k, v))) = (&cur, line.split_once('=')) {
            if k.trim() == "url" && !remotes.iter().any(|(n, _)| n == name) {
                remotes.push((name.clone(), v.trim().to_owned()));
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
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let rest = rest.split_once('@').map_or(rest, |(_, r)| r);
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    let path = rest.strip_prefix("github.com")?;
    let path = path.strip_prefix(['/', ':'])?.trim_end_matches('/');
    let (owner, repo) = path.split_once('/')?;
    pair(owner, repo.split('/').next()?)
}

/// `own#N` for each bare `#N` in `cs`: at the start or after a space or `(`,
/// so `o/r#5`, `C#` and `&#39;` are not it. First-seen order.
pub(crate) fn bare(cs: &[char], own: &str) -> Vec<String> {
    let mut out = Vec::new();
    for i in (0..cs.len()).filter(|&i| cs[i] == '#') {
        let before = i == 0 || cs[i - 1].is_whitespace() || cs[i - 1] == '(';
        if let Some((n, _)) = digits(cs, i + 1).filter(|_| before) {
            out.push(format!("{own}#{n}"));
        }
    }
    out
}

#[cfg(test)]
#[path = "ownrepo_tests.rs"]
mod tests;
