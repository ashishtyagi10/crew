//! Typed entities in text: people, repos and issues. Model-free like the rest
//! of `extract` — it runs after every turn on both sides, so it is a scanner
//! with a few firm rules, not a classifier.
//!
//! The rules lean on silence. A bare `a/b` is a file path far more often than
//! a repo and a bare `#12` could be anything, so a repo is named only inside a
//! github.com URL or right before `#N`, and `#N` alone is nothing. A missed
//! entity costs one line of recall; a wrong one is a node every later turn
//! about that path gets joined to.
use crate::broker::recall::node::Kind;

#[path = "ghrefs.rs"]
mod ghrefs;

/// Entities returned per kind per side of a turn (see `extract::TOPICS_MAX`).
pub(crate) const MAX: usize = 6;

/// `@words` that are annotations or workflow tags, never a person.
const NOT_PEOPLE: &[&str] = &[
    "next",
    "done",
    "here",
    "param",
    "returns",
    "return",
    "override",
    "derive",
    "test",
    "see",
    "deprecated",
    "author",
    "since",
    "throws",
];

/// One entity: its kind and match key (lowercased; a handle keeps its `@`,
/// an issue is `owner/repo#N`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Found {
    pub kind: Kind,
    pub key: String,
}

/// The repo an issue key belongs to: `o/r#12` is `o/r`.
pub(crate) fn repo_of(issue: &str) -> Option<&str> {
    issue.split_once('#').map(|(r, _)| r)
}

/// Every entity in `text`, first-seen order, deduplicated, each kind capped.
/// An issue is followed by its repo, so a caller can join the pair.
pub(crate) fn find(text: &str) -> Vec<Found> {
    let cs: Vec<char> = text.chars().collect();
    let mut out: Vec<Found> = Vec::new();
    let mut add = |kind: Kind, key: String| {
        let f = Found { kind, key };
        if !out.contains(&f) && out.iter().filter(|o| o.kind == kind).count() < MAX {
            out.push(f);
        }
    };
    for key in ghrefs::issues(&cs) {
        if let Some(r) = repo_of(&key) {
            add(Kind::Repo, r.to_owned());
        }
        add(Kind::Issue, key);
    }
    for key in ghrefs::repos(&cs) {
        add(Kind::Repo, key);
    }
    for key in people(&cs) {
        add(Kind::Person, key);
    }
    out
}

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric()
}

/// Emails and `@handles`, in order.
fn people(cs: &[char]) -> Vec<String> {
    let mut out = Vec::new();
    for (i, _) in cs.iter().enumerate().filter(|(_, c)| **c == '@') {
        if i > 0 && word(cs[i - 1]) {
            out.extend(email(cs, i));
        } else {
            out.extend(handle(cs, i));
        }
    }
    out
}

/// The email around the `@` at `at`, lowercased.
fn email(cs: &[char], at: usize) -> Option<String> {
    let local = |c: &char| word(*c) || "._%+-".contains(*c);
    let start = (0..at).rev().take_while(|&j| local(&cs[j])).last()?;
    let mut end = at + 1;
    while end < cs.len() && (word(cs[end]) || cs[end] == '.' || cs[end] == '-') {
        end += 1;
    }
    let s: String = cs[start..end].iter().collect();
    let s = s.trim_end_matches(['.', '-']).to_lowercase();
    let tld = s.rsplit_once('.')?.1;
    let ok = s.split_once('@').is_some_and(|(_, d)| d.contains('.')) && tld.len() >= 2;
    (ok && tld.chars().all(|c| c.is_ascii_alphabetic())).then_some(s)
}

/// The GitHub-style `@handle` at `at`, keyed with its `@`, lowercased.
fn handle(cs: &[char], at: usize) -> Option<String> {
    let run: String = cs[at + 1..]
        .iter()
        .take_while(|c| word(**c) || **c == '-')
        .collect();
    let next = cs.get(at + 1 + run.chars().count()).copied();
    // `@types/node`, `@scope.pkg`: a package scope, not a person.
    let scope = next == Some('/')
        || (next == Some('.') && cs.get(at + 2 + run.len()).is_some_and(|c| word(*c)));
    let h = run.trim_end_matches('-').to_lowercase();
    let fits = !h.is_empty() && h.len() <= 39 && !h.starts_with('-') && run.len() <= 39;
    (fits && !scope && !NOT_PEOPLE.contains(&h.as_str())).then(|| format!("@{h}"))
}

#[cfg(test)]
#[path = "entities_tests.rs"]
mod tests;
