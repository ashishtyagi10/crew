//! Slash constructs typed into the `/crew` pane. Anything starting with `/`
//! is a broker command rather than a task: `/help` lists the constructs,
//! `/model` reports the roster with each agent's current model.
use crate::PluginEvent;

use super::adapter::Adapter;
use super::inline::refuse;
use super::relay::msg;
use super::session::Session;

/// Whether `text` addresses the broker's command router.
pub(crate) fn is_command(text: &str) -> bool {
    text.trim_start().starts_with('/')
}

/// Whether a command answers instantly (no agent calls) — those run inline on
/// the stdin loop even while a long construct occupies the worker thread.
pub(crate) fn is_quick(text: &str) -> bool {
    let line = text.trim().trim_start_matches('/');
    let mut parts = line.split_whitespace();
    let cmd = parts.next().unwrap_or("");
    // `/server:prompt` calls an MCP server: a task, never inline.
    if cmd.contains(':') {
        return false;
    }
    // `/model <n>` and `/model <provider>` may start a device sign-in — a
    // minutes-long poll that must run as a background task, never inline on
    // the stdin loop. `/model <agent> <model>` (two words) only pins.
    if cmd == "model" {
        let one = parts.next();
        if one.is_some_and(|a| !a.eq_ignore_ascii_case("all")) && parts.next().is_none() {
            return false;
        }
    }
    // Retired commands (`/fan`, `/goal`, `/skill`, …) are absent on purpose:
    // they answer with an instant hint, so they must not occupy a worker slot.
    // Nothing left here touches files: putting a checkpoint back is a
    // sentence now ("undo that"), gated on the user's own confirm word.
    is_command(text)
}

/// The `/help` text lives in its own file (see `helptext`).
#[path = "helptext.rs"]
mod helptext;
#[path = "promptcmd.rs"]
mod promptcmd;
pub(crate) use helptext::HELP;

/// The one-line summary `/help` gives for `name` (no leading slash), if it has
/// one: the text after the em dash on the first `HELP` line naming it.
///
/// Exposed so a host's palette shows the broker's own words, not a hand-written copy
/// that drifts (it once said `/goal` "set the crew's shared goal" while it looped).
pub fn construct_summary(name: &str) -> Option<&'static str> {
    HELP.lines().find_map(|line| {
        let line = line.trim_start();
        let rest = line.strip_prefix('/')?;
        let end = rest.chars().take_while(char::is_ascii_alphanumeric).count();
        (rest.get(..end)? == name)
            .then(|| line.split_once(" \u{2014} ").map(|(_, s)| s.trim()))
            .flatten()
    })
}

/// Expand a built-in single-letter slash alias in the FIRST token, preserving
/// the rest: `/s` → `/status`, `/m coder qwen` → `/model coder qwen`. Returns
/// the input unchanged when the first token isn't a known alias.
pub fn expand_alias(trimmed: &str) -> String {
    const ALIASES: &[(&str, &str)] = &[
        ("/h", "/help"),
        ("/d", "/diff"),
        ("/m", "/model"),
        ("/r", "/reload"),
    ];
    let (head, rest) = trimmed
        .split_once(char::is_whitespace)
        .unwrap_or((trimmed, ""));
    for (short, long) in ALIASES {
        if head == *short {
            return if rest.is_empty() {
                (*long).to_string()
            } else {
                format!("{long} {rest}")
            };
        }
    }
    trimmed.to_string()
}

/// Construct names this router recognizes — the candidate list for
/// [`closest_construct`], and the source a host should build its palette
/// from rather than keeping a second copy (see [`constructs`]).
const CONSTRUCTS: &[&str] = &[
    "help", "model", "logout", "doctor", "reload", "diff", "stop", "clear",
];

/// Every construct the broker answers, without the leading slash. Exposed so
/// a host can ASSERT its palette against the router instead of maintaining a
/// parallel list — `/reload` shipped for eleven releases as a working command
/// no palette offered, because two lists existed and nothing compared them.
pub fn broker_constructs() -> &'static [&'static str] {
    CONSTRUCTS
}

/// The known construct whose name is closest to `typo`, if one is close
/// enough — sharing a 2+ char prefix, or within edit distance 2 — else `None`.
fn closest_construct(typo: &str) -> Option<&'static str> {
    let typo = typo.to_ascii_lowercase();
    CONSTRUCTS
        .iter()
        .filter(|c| {
            let shared_prefix = typo
                .chars()
                .zip(c.chars())
                .take_while(|(a, b)| a == b)
                .count();
            shared_prefix >= 2 || crew_hive::tools::near::levenshtein(&typo, c) <= 2
        })
        .min_by_key(|c| crew_hive::tools::near::levenshtein(&typo, c))
        .copied()
}

/// [`answer`], with a refusal said as smith's words: what a task runs.
pub(crate) fn handle(
    session: &mut Session,
    text: &str,
    tick_emit: &std::sync::Arc<dyn Fn(PluginEvent) + Send + Sync>,
    emit: &mut dyn FnMut(PluginEvent) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let res = answer(session, text, tick_emit, emit);
    super::inline::settle(res, emit).map(|_| ())
}

/// Handle a `/command` line; emits reply events through `emit`, and ends on `inline::Refused`
/// when there was nothing to do. `tick_emit` serves
/// `/server:prompt`, which routes its text like a typed message.
pub(crate) fn answer(
    session: &mut Session,
    text: &str,
    tick_emit: &std::sync::Arc<dyn Fn(PluginEvent) + Send + Sync>,
    emit: &mut dyn FnMut(PluginEvent) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let line = text.trim().trim_start_matches('/');
    let (cmd, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    // Retired as commands: the intent router recognizes the plain-language
    // ask and reaches the same capability. The hint teaches the phrasing
    // rather than silently reinterpreting.
    if let Some((_, hint)) = super::retired::RETIRED.iter().find(|(c, _)| *c == cmd) {
        return refuse(*hint);
    }
    match cmd {
        "help" => emit(msg("agent smith", promptcmd::help(session))),
        "model" => super::modelcmd::model_cmd(session, rest, emit),
        "logout" => super::logincmd::logout_cmd(session, rest, emit),
        "diff" => super::diff::diff_cmd(emit),
        "doctor" => emit(msg(
            "agent smith",
            super::doctor::render(&super::doctor::gather(session)),
        )),
        "reload" => reload_cmd(session, emit),
        other if promptcmd::is_prompt(other) => {
            promptcmd::run(session, other, rest, tick_emit, emit)
        }
        other => refuse(match closest_construct(other) {
            // `/clear now`: the bare `/clear` is answered before here.
            Some(s) if s == other => format!("/{s} takes nothing after it — send /{s} alone"),
            Some(s) => format!("unknown construct /{other} — did you mean /{s}? (or /help)"),
            None => format!("unknown construct /{other} — try /help"),
        }),
    }
}

/// `/reload` — pick up extension edits without a restart. Skills and plugin
/// manifests already re-read from disk on every use, so this reports what's
/// there now; MCP is forced to re-read `mcp.json`, drop every connection, and
/// re-list tools on next use. A fresh Roster event updates the pane's badges.
fn reload_cmd(
    session: &mut Session,
    emit: &mut dyn FnMut(PluginEvent) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let skills = super::skills::load();
    let plugins: Vec<String> = super::plugins::load()
        .iter()
        .filter(|p| p.probe())
        .map(|p| p.name().to_string())
        .collect();
    let servers = session.lock_mcp().reload();
    // Integrations are read fresh per task: this only REPORTS them, so a manifest dropped in is acknowledged.
    let integrations: Vec<String> = super::integration::load()
        .iter()
        .map(|i| {
            format!(
                "{} ({})",
                i.name,
                super::wording::count(i.tools.len(), "tool")
            )
        })
        .collect();
    emit(super::rosterev::roster(session.registry().infos()))?;
    let list = |names: Vec<String>| {
        if names.is_empty() {
            "none".to_string()
        } else {
            format!("{} \u{2014} {}", names.len(), names.join(", "))
        }
    };
    emit(msg(
        "agent smith",
        format!(
            "reloaded from disk:\n\
             \u{25aa} skills: {}\n\
             \u{25aa} plugin agents: {}\n\
             \u{25aa} integrations: {}\n\
             \u{25aa} mcp: {}",
            list(skills.into_iter().map(|s| s.name).collect()),
            list(plugins),
            list(integrations),
            if servers.is_empty() {
                "none configured".to_string()
            } else {
                format!("{} \u{2014} reconnecting on next use", servers.join(", "))
            },
        ),
    ))
}

#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "commands_retire_tests.rs"]
mod retire_tests;
