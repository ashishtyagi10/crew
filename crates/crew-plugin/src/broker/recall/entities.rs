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
#[path = "ownrepo.rs"]
pub(crate) mod ownrepo;
#[path = "people.rs"]
mod people;

/// Entities returned per kind per side of a turn (see `extract::TOPICS_MAX`).
pub(crate) const MAX: usize = 6;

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
#[cfg(test)]
pub(crate) fn find(text: &str) -> Vec<Found> {
    find_in(text, None)
}

/// [`find`] in a project whose own repo is `own`: a bare `#12` is then
/// `own#12`.
pub(crate) fn find_in(text: &str, own: Option<&str>) -> Vec<Found> {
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
    for key in own.map(|o| ownrepo::bare(&cs, o)).unwrap_or_default() {
        add(Kind::Repo, own.unwrap_or_default().to_owned());
        add(Kind::Issue, key);
    }
    for key in ghrefs::repos(&cs) {
        add(Kind::Repo, key);
    }
    for key in people::find(&cs) {
        add(Kind::Person, key);
    }
    out
}

#[cfg(test)]
#[path = "entities_tests.rs"]
mod tests;
