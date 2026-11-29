//! A server's prompts as `/<server>:<prompt>` commands the person types.
//!
//! The host half: find the server a typed name belongs to, check the prompt
//! and its arguments against `prompts/list`, call `prompts/get`, and turn the
//! returned messages into the task text the broker runs the way a skill's body
//! runs. The words after the name are `promptargs.rs`'s; the broker's side
//! (precedence against skills, `/help`, running the task) is `broker/promptcmd.rs`.
use serde_json::{json, Value};

use super::super::client::prompts::Prompt;
use super::super::{content, McpHost};

#[path = "promptargs.rs"]
mod promptargs;

/// Chars of a prompt's text the task keeps: the cap `read_resource` puts on a
/// resource, so one server's template cannot fill the context by itself.
const TEXT_CAP: usize = 6_000;

/// The messages' text, one block per message, blank-line separated.
///
/// Roles are dropped on purpose: crew runs the result as ONE user task, the
/// way Claude Code does, and a labelled "assistant:" turn inside it would read
/// as the model's own words. Non-text content is described by
/// [`content::text_of`] (`[image image/png, 2 KB]`), never pasted.
pub(crate) fn join(messages: &[Value]) -> String {
    let parts: Vec<String> = messages
        .iter()
        .map(|m| {
            content::text_of(&json!({"content": [m.get("content").cloned().unwrap_or_default()]}))
        })
        .filter(|t| !t.trim().is_empty())
        .collect();
    crew_hive::clip_middle(&parts.join("\n\n"), TEXT_CAP)
}

impl McpHost {
    /// The server a typed command name (`docs:review`) starts with, and the
    /// prompt name after it. The LONGEST matching server wins, so a server
    /// called `a:b` is not shadowed by one called `a`.
    fn split_prompt<'a>(&self, cmd: &'a str) -> Option<(String, &'a str)> {
        self.servers
            .keys()
            .filter_map(|s| Some((s, cmd.strip_prefix(s.as_str())?.strip_prefix(':')?)))
            .filter(|(_, p)| !p.is_empty())
            .max_by_key(|(s, _)| s.len())
            .map(|(s, p)| (s.clone(), p))
    }

    /// Every prompt of every server that is ALREADY connected and declared
    /// prompts, as `(server, prompt)`, from the listing each connection kept.
    /// It never connects and never calls a server: `/help` runs on the
    /// broker's stdin loop. A server's first listing happens when its tools
    /// are listed ([`Self::warm_prompts`]) and again on every prompt command.
    pub fn prompts(&mut self) -> Vec<(String, Prompt)> {
        self.sync();
        let mut out = Vec::new();
        for (s, c) in self.clients.iter_mut().filter(|(_, c)| c.has_prompts()) {
            let listed = c.cached_prompts().unwrap_or_default();
            out.extend(listed.iter().map(|p| (s.clone(), p.clone())));
        }
        out
    }

    /// List `server`'s prompts once, right after it connected, so `/help` has
    /// them. A failure is not the tool listing's: `/help` just shows none.
    pub(super) fn warm_prompts(&mut self, server: &str) {
        if let Some(c) = self.clients.get_mut(server).filter(|c| c.has_prompts()) {
            let _ = c.list_prompts();
        }
    }

    /// `/help` rows for [`Self::prompts`]: `(command, line)`, the line being
    /// the command with its arguments (`<required> [optional]`) and the
    /// server's description, so what to type is on screen before typing it.
    pub fn prompt_help(&mut self) -> Vec<(String, String)> {
        self.prompts()
            .into_iter()
            .map(|(s, p)| {
                let cmd = format!("{s}:{}", p.name);
                let usage = promptargs::usage(&cmd, &p.args);
                let line = match p.description.lines().next().unwrap_or("").trim() {
                    "" => usage,
                    d => format!("{usage} \u{2014} {d}"),
                };
                (cmd, crew_hive::clip_middle(&line, 200))
            })
            .collect()
    }

    /// Run `cmd` (`server:prompt`, no slash) with the typed `rest`: `None`
    /// when `cmd` names no configured server (not ours to answer), else the
    /// task text or the one-line reason there is none.
    pub fn prompt_task(&mut self, cmd: &str, rest: &str) -> Option<Result<String, String>> {
        self.sync();
        let (server, name) = self.split_prompt(cmd)?;
        Some(self.prompt_text(&server, name, cmd, rest))
    }

    /// The MCP lock is held for the `prompts/list` and `prompts/get` calls,
    /// the same as for tool calls.
    fn prompt_text(
        &mut self,
        server: &str,
        name: &str,
        cmd: &str,
        rest: &str,
    ) -> Result<String, String> {
        let c = self.client(server)?;
        if !c.has_prompts() {
            return Err(format!("mcp {server} declares no prompts"));
        }
        let listed = c.list_prompts()?;
        let Some(p) = listed.iter().find(|p| p.name == name) else {
            let names: Vec<&str> = listed.iter().map(|p| p.name.as_str()).collect();
            let kind = format!("prompt on {server}");
            return Err(crew_hive::tools::near::unknown(&kind, name, &names, ""));
        };
        let args = promptargs::map(cmd, &p.args, rest)?;
        let got = c.get_prompt(name, &args);
        let messages = got.inspect_err(|_| self.drop_client(server))?;
        match join(&messages) {
            t if t.is_empty() => Err(format!("{cmd} returned no text")),
            t => Ok(t),
        }
    }
}

#[cfg(test)]
#[path = "promptrun_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "promptjoin_tests.rs"]
mod join_tests;

#[cfg(test)]
#[path = "promptcache_tests.rs"]
mod cache_tests;
