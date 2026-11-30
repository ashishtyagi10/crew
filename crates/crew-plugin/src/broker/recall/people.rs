//! People in text: emails and `@handles`. The half of `entities` that guesses
//! most, so it is the half with the longest list of what is not one.

/// `@words` that are annotations, decorators, at-rules or channel pings,
/// never a person.
const NOT_PEOPLE: &[&str] = &[
    // crew's own routing words: `@claude <task>` names an engine, not a person
    // (19 of 37 turns in crew's own log on 2026-11-30).
    "claude",
    "codex",
    "gemini",
    "smith",
    "crew",
    "qwen",
    "deepseek",
    "nvidia",
    "ollama",
    "openai",
    "anthropic",
    "grok",
    "agent",
    "all",
    "swarm",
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
    "property",
    "staticmethod",
    "classmethod",
    "dataclass",
    "media",
    "import",
    "keyframes",
    "objc",
    "font-face",
    "supports",
    "tailwind",
    "apply",
    "layer",
    "pytest",
    "mock",
    "patch",
    "app",
    "router",
    "click",
    "everyone",
    "channel",
];
/// Trailers that name people by role in every commit message.
const TRAILERS: &[&str] = &["co-authored-by:", "signed-off-by:"];
/// A top-level domain that is really a file extension: `logo@2x.png`.
const FILE_TLDS: &[&str] = &[
    "png", "jpg", "jpeg", "svg", "gif", "webp", "js", "ts", "rs", "md", "json", "css", "html",
];

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric()
}

/// Emails and `@handles`, in order.
pub(super) fn find(cs: &[char]) -> Vec<String> {
    let mut out = Vec::new();
    for line in cs.split(|c| *c == '\n') {
        let head: String = line.iter().collect::<String>().trim_start().to_lowercase();
        if TRAILERS.iter().any(|t| head.starts_with(t)) {
            continue; // a trailer repeats the commit's people, not the task's
        }
        for (i, _) in line.iter().enumerate().filter(|(_, c)| **c == '@') {
            if i > 0 && word(line[i - 1]) {
                out.extend(email(line, i));
            } else {
                out.extend(handle(line, i));
            }
        }
    }
    out
}

/// The email around the `@` at `at`, lowercased.
fn email(cs: &[char], at: usize) -> Option<String> {
    let local = |c: &char| word(*c) || "._%+-".contains(*c);
    let start = (0..at).rev().take_while(|&j| local(&cs[j])).last()?;
    let token: String = cs[..at]
        .iter()
        .rev()
        .take_while(|c| !c.is_whitespace())
        .collect();
    if token.contains("//:") {
        return None; // `https://user:pw@host.com`: a URL's authority
    }
    let mut end = at + 1;
    while end < cs.len() && (word(cs[end]) || cs[end] == '.' || cs[end] == '-') {
        end += 1;
    }
    let s: String = cs[start..end].iter().collect();
    let s = s.trim_end_matches(['.', '-']).to_lowercase();
    // `see...bob@x.com`: an ellipsis is prose, and no address has `..`.
    let s = s.rsplit("..").next().unwrap_or(&s);
    let s = s.trim_start_matches(['.', '_', '%', '+', '-']);
    let (name, domain) = s.split_once('@')?;
    let tld = domain.rsplit_once('.')?.1;
    let scale =
        |t: &str| t.len() == 2 && t.starts_with(|c: char| c.is_ascii_digit()) && t.ends_with('x');
    let first = domain.split('.').next().unwrap_or("");
    let bot = matches!(name, "noreply" | "no-reply" | "git")
        || domain.ends_with("noreply.github.com")
        || FILE_TLDS.contains(&tld)
        || scale(first)
        || name.len() > 1 && scale(&name[name.len() - 2..]);
    let ok = !name.is_empty() && domain.contains('.') && tld.len() >= 2;
    (ok && !bot && tld.chars().all(|c| c.is_ascii_alphabetic())).then(|| s.to_owned())
}

/// The GitHub-style `@handle` at `at`, keyed with its `@`, lowercased.
fn handle(cs: &[char], at: usize) -> Option<String> {
    let run: String = cs[at + 1..]
        .iter()
        .take_while(|c| word(**c) || **c == '-')
        .collect();
    let next = cs.get(at + 1 + run.chars().count()).copied();
    // `@types/node`, `@scope.pkg`: a package scope, not a person. `@a_b`
    // too: a GitHub handle has no `_`, so a name with one is not a handle.
    let scope = matches!(next, Some('/' | '_'))
        || (next == Some('.') && cs.get(at + 2 + run.len()).is_some_and(|c| word(*c)));
    let h = run.trim_end_matches('-').to_lowercase();
    // `@Component`, `@Entity`: decorators are capitalised, handles are not.
    let caps = run.starts_with(|c: char| c.is_ascii_uppercase());
    let fits = !h.is_empty() && h.len() <= 39 && !h.starts_with('-') && run.len() <= 39;
    (fits && !scope && !caps && !NOT_PEOPLE.contains(&h.as_str())).then(|| format!("@{h}"))
}

#[cfg(test)]
#[path = "people_tests.rs"]
mod tests;
