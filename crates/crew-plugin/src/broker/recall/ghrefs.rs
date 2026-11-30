//! GitHub references in text: `owner/repo#N`, issue and PR URLs, and the
//! repos inside github.com URLs. The scanning half of `entities`.

/// Hosts' own top-level paths that look like `owner/repo` and are not.
const NOT_OWNERS: &[&str] = &[
    "orgs",
    "settings",
    "topics",
    "marketplace",
    "sponsors",
    "apps",
    "users",
    "features",
    "about",
    "pricing",
    "notifications",
    "login",
    "search",
    "collections",
];
/// Path roots of a source tree: `src/lib` is a directory, not an owner.
const PATH_ROOTS: &[&str] = &[
    "src",
    "crates",
    "docs",
    "lib",
    "bin",
    "scripts",
    "tests",
    "test",
    "packages",
    "app",
    "assets",
    "examples",
    "target",
    "build",
    "dist",
    "node_modules",
    ".github",
];
/// A `repo` ending like this is a file (`src/main.rs#12`), not a repo. Only
/// the types a source tree names by `dir/file`: `three.js` is a real repo.
const FILE_ENDS: &[&str] = &[".rs", ".md", ".toml", ".json"];

fn owner_ok(o: &str) -> bool {
    let ok = !o.is_empty() && o.len() <= 39 && !o.starts_with('-') && !o.ends_with('-');
    let lo = o.to_lowercase();
    let host = NOT_OWNERS.contains(&lo.as_str()) || PATH_ROOTS.contains(&lo.as_str());
    ok && o.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') && !host
}

fn repo_ok(r: &str) -> bool {
    let name = r.to_lowercase();
    let ok = !r.is_empty()
        && r.len() <= 100
        && r.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
    ok && !name.starts_with('.') && !FILE_ENDS.iter().any(|e| name.ends_with(e))
}

/// `owner/repo` lowercased, or `None` when either half is not a name.
pub(super) fn pair(owner: &str, repo: &str) -> Option<String> {
    let repo = repo
        .strip_suffix(".git")
        .unwrap_or(repo)
        .trim_end_matches('.');
    (owner_ok(owner) && repo_ok(repo)).then(|| format!("{owner}/{repo}").to_lowercase())
}

/// The text after `at` up to the first char that is not a path segment's.
fn segment(cs: &[char], at: usize) -> (String, usize) {
    let s: String = cs[at.min(cs.len())..]
        .iter()
        .take_while(|c| c.is_ascii_alphanumeric() || "-_.".contains(**c))
        .collect();
    let n = s.chars().count();
    (s, at + n)
}

pub(super) fn digits(cs: &[char], at: usize) -> Option<(String, usize)> {
    let d: String = cs
        .get(at..)?
        .iter()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    let end = at + d.len();
    let glued = cs.get(end).is_some_and(|c| c.is_ascii_alphanumeric());
    ((1..=7).contains(&d.len()) && !glued).then_some((d, end))
}

fn has(cs: &[char], at: usize, pat: &str) -> bool {
    pat.chars()
        .enumerate()
        .all(|(k, p)| cs.get(at + k).is_some_and(|c| c.to_ascii_lowercase() == p))
}

/// `owner/repo` and where its URL path went on: after `github.com/`.
fn url_repos(cs: &[char]) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    // `github.com:o/r.git` is the ssh remote of the same repo.
    for i in (0..cs.len()).filter(|&i| has(cs, i, "github.com/") || has(cs, i, "github.com:")) {
        if i > 0 && (cs[i - 1].is_ascii_alphanumeric() || cs[i - 1] == '.') {
            continue; // `notgithub.com`
        }
        let (owner, at) = segment(cs, i + 11);
        if cs.get(at) != Some(&'/') {
            continue;
        }
        let (repo, end) = segment(cs, at + 1);
        out.extend(pair(&owner, &repo).map(|k| (k, end)));
    }
    out
}

/// `owner/repo#N` in prose and `…/owner/repo/issues|pull/N` in URLs.
pub(super) fn issues(cs: &[char]) -> Vec<String> {
    let mut out = Vec::new();
    for (key, end) in url_repos(cs) {
        // `github.com/o/r#12` is the same issue, as GitHub shows it.
        if cs.get(end) == Some(&'#') {
            out.extend(digits(cs, end + 1).map(|(n, _)| format!("{key}#{n}")));
        }
        for kind in ["/issues/", "/pull/"] {
            if has(cs, end, kind) {
                out.extend(digits(cs, end + kind.len()).map(|(n, _)| format!("{key}#{n}")));
            }
        }
    }
    for (i, _) in cs.iter().enumerate().filter(|(_, c)| **c == '#') {
        let Some((n, _)) = digits(cs, i + 1) else {
            continue;
        };
        let start = (0..i)
            .rev()
            .take_while(|&j| cs[j].is_ascii_alphanumeric() || "-_./".contains(cs[j]))
            .last();
        let tok: String = start.map(|s| cs[s..i].iter().collect()).unwrap_or_default();
        if let Some((o, r)) = tok.split_once('/').filter(|(_, r)| !r.contains('/')) {
            out.extend(pair(o, r).map(|k| format!("{k}#{n}")));
        }
    }
    out
}

/// Repos named by a github.com URL, whatever page of it was linked.
pub(super) fn repos(cs: &[char]) -> Vec<String> {
    url_repos(cs).into_iter().map(|(k, _)| k).collect()
}
