//! The recalled block: what the graph found, rendered for the front of a task.
//!
//! Shaped like the thread's block (`thread::context`) on purpose — same
//! voice, same clip marker, same "newest first, freshest survives a tight
//! budget" rule — because from the model's side they are one paragraph of
//! context with two sources: this session (the thread) and every session
//! before it (the graph).
use crate::broker::thread::clip_chars;

use super::graph::Graph;
use super::known::{self, KNOWN};
use super::query;
use super::ruled::RULED;

/// Chars the block may take in front of a task. Half the thread's cap: a
/// recollection is a prompt, not the record.
pub(crate) const RECALL_CAP: usize = 1024;
/// Turns recalled at most, however much budget is left.
const TURNS_MAX: usize = 4;
/// Files named on the trailing line.
const FILES_MAX: usize = 4;
/// Pages named on the trailing line. Fewer than the files, because a URL is
/// four times the width of a path and the block is paying by the char.
const PAGES_MAX: usize = 2;
const HEAD: &str = "From earlier work in this project:";

/// What a recall came to: the block itself and the counts the pane says out
/// loud (`context: … recalled 2 turns (up to 3w ago)`). One value, because a
/// line that reports a recall the run did not actually carry is worse than
/// no line — the counts are taken from the rendered block, not from a second
/// query that might rank differently.
pub(crate) struct Recalled {
    pub text: String,
    pub turns: usize,
    /// Epoch-ms of the OLDEST turn quoted — "from 3w ago" is about reach.
    ///
    /// Only the turns are counted. The files line is part of the block and
    /// not part of the claim: the pane says how far back the MEMORY reached,
    /// and a count of paths would read like a promise the run touched them.
    pub oldest_ms: u64,
    /// The names on the block's `Known:` line, for the pane to say.
    pub knows: Vec<String>,
}

/// The block, or `None` when the graph has nothing to say about `text` — in
/// which case the task passes through byte-identical, which is what the test
/// for a cold start asserts.
pub(crate) fn block(
    g: &Graph,
    text: &str,
    skip: &[String],
    now_ms: u64,
    budget: usize,
) -> Option<Recalled> {
    let mut left = budget.checked_sub(HEAD.len() + 8)?;
    let mut lines: Vec<String> = Vec::new();
    let mut oldest_ms = u64::MAX;
    let mut quoted = 0usize;
    let hits = query::turns(g, text, skip, TURNS_MAX);
    for (i, h) in hits.iter().enumerate() {
        let Some(n) = g.node(h.id) else { continue };
        // An even share of what is LEFT among the turns still to come. It
        // was `left / TURNS_MAX` at every step, so four turns got 221, 158,
        // 110 and 74 chars and a quarter of the budget went unspent.
        // The label is held back from it below (14, or 52 with a marker
        // for a correction's longer one), so a line never passes it.
        let share = left / (hits.len() - i);
        let room = share.max(64).min(left);
        if room < 48 {
            break;
        }
        let when = ago(n.last_ms, now_ms);
        let line = match n.text.strip_prefix(RULED) {
            // Labelled, so it reads as a constraint (the user said no, or an
            // approach failed) and not as an answer crew gave once.
            Some(what) => format!(
                "- ruled out before ({when}): {}",
                clip_chars(&flatten(what), room.saturating_sub(52))
            ),
            None => format!("- {when} \u{2014} {}", exchange(&n.text, room - 14)),
        };
        left = left.saturating_sub(line.chars().count() + 1);
        oldest_ms = oldest_ms.min(n.last_ms);
        quoted += 1;
        lines.push(line);
    }
    let files = super::samefile::once(query::files(g, text, FILES_MAX));
    if !files.is_empty() {
        let line = format!("- files that came up: {}", files.join(", "));
        if line.chars().count() < left {
            // Charged against the budget, which it did not have to be while
            // it was the last line in the block. It is not any more.
            left -= line.chars().count();
            lines.push(line);
        }
    }
    // After the files, because a path is where work happened and a URL is
    // only where an answer came from — and last in means first cut when the
    // budget is tight.
    let pages = query::pages(g, text, PAGES_MAX);
    if !pages.is_empty() {
        let line = format!("- pages read: {}", pages.join(", "));
        if line.chars().count() < left {
            left -= line.chars().count() + 1;
            lines.push(line);
        }
    }
    if lines.is_empty() {
        return None;
    }
    // Last in, so first out of a tight budget: the entities are a pointer,
    // the turns and files above are the content.
    let ids: Vec<_> = hits.iter().map(|h| h.id).collect();
    let known = known::line(g, text, &ids, left, now_ms);
    let knows = known.as_deref().map(known::names).unwrap_or_default();
    lines.extend(known);
    Some(Recalled {
        text: format!("{HEAD}\n{}", lines.join("\n")),
        turns: quoted,
        oldest_ms: oldest_ms.min(now_ms),
        knows,
    })
}

/// `prompt` with the recalled block taken out, or `None` when it has none.
///
/// The relay drops it first when a follow-up outgrows the model's context
/// (`TurnSpec::shed`, `hopturn`): of what rides in front of a task it is the one part that is
/// a guess, turns a word matched, where the project card and AGENTS.md are
/// the project's own word and stay. Read back by the shape [`block`] writes,
/// the head on a line of its own and one `- ` line per entry, so a task that
/// merely quotes the head keeps it.
pub(crate) fn cut(prompt: &str) -> Option<String> {
    let at = prompt
        .match_indices(&format!("{HEAD}\n- "))
        .map(|(i, _)| i)
        .find(|&i| i == 0 || prompt[..i].ends_with('\n'))?;
    let body = &prompt[at + HEAD.len() + 1..];
    let end: usize = body
        .split_inclusive('\n')
        .take_while(|l| l.starts_with("- ") || l.starts_with(KNOWN))
        .map(str::len)
        .sum();
    let after = body[end..].trim_start_matches('\n');
    Some(format!("{}{after}", &prompt[..at]))
}

/// A stored exchange in about `room` chars, the request and the answer each
/// clipped on its own: the request up to half, the answer the rest (as the
/// thread does, `thread::render`). One head clip over both gave a long
/// request all of it, and what was DECIDED never reached the next task.
fn exchange(stored: &str, room: usize) -> String {
    const ANSWERED: &str = "\ncrew answered: ";
    // Two clip markers' worth held back, so the line stays near `room`.
    let body = room.saturating_sub(ANSWERED.len() + 2 * 22);
    let (Some((asked, answered)), true) = (stored.split_once(ANSWERED), body >= 48) else {
        return clip_chars(&flatten(stored), room.saturating_sub(22));
    };
    let (asked, answered) = (flatten(asked), flatten(answered));
    let ask_max = asked.chars().count().min(body / 2);
    let asked = clip_chars(&asked, ask_max);
    format!(
        "{asked} crew answered: {}",
        clip_chars(&answered, body - ask_max)
    )
}

/// A turn is stored over two lines; in the block it is one.
fn flatten(s: &str) -> String {
    s.replace('\n', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// How long ago, in the coarsest unit that is still true. A clock the user
/// never set, so never a date: "3 days ago" needs no timezone to be right.
pub(crate) fn ago(then_ms: u64, now_ms: u64) -> String {
    let secs = now_ms.saturating_sub(then_ms) / 1000;
    match secs {
        0..=90 => "just now".to_string(),
        s if s < 3600 => format!("{}m ago", s / 60),
        s if s < 86_400 => format!("{}h ago", s / 3600),
        s if s < 86_400 * 14 => format!("{}d ago", s / 86_400),
        s => format!("{}w ago", s / (86_400 * 7)),
    }
}

#[cfg(test)]
#[path = "block_tests.rs"]
mod tests;
