//! The client half of MCP prompts: `prompts/list` and `prompts/get`.
//!
//! A prompt is a server-authored task template (a code review, a commit
//! message, "explain this table") that a person starts on purpose; Claude Code
//! shows them as `/mcp__server__prompt`, Gemini CLI and Cline likewise. Only
//! a server that DECLARED `capabilities.prompts` is asked, so a tools-only
//! server never sees a `prompts/*` request. What the person types and how the
//! reply runs is `promptrun.rs`.
//!
//! The last listing is kept on the connection ([`McpClient::cached_prompts`]),
//! so `/help` reads it and never calls the server: it runs on the broker's
//! stdin loop. Listing refreshes it (a prompt command, a server's first
//! listing), `notifications/prompts/list_changed` clears it, and a dropped
//! connection takes it along.
use serde_json::{json, Map, Value};

use super::{McpClient, PAGES};

/// One argument a prompt declares.
#[derive(Debug, Clone, PartialEq)]
pub struct PromptArg {
    pub name: String,
    pub description: String,
    pub required: bool,
}

/// One entry of `prompts/list`.
#[derive(Debug, Clone, PartialEq)]
pub struct Prompt {
    pub name: String,
    /// `description`, else `title`: the line `/help` shows.
    pub description: String,
    pub args: Vec<PromptArg>,
}

/// `s` without control chars (ESC, a lone `\r`, ...) that would repaint a
/// terminal row; `\n` stays so a description keeps its first line.
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| *c == '\n' || !c.is_control())
        .collect()
}

fn parse(v: &Value) -> Option<Prompt> {
    let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(clean);
    // A name is typed after `/server:`; one with a space or control char could
    // never be typed, and would be drawn as something else in `/help`.
    let name = v
        .get("name")
        .and_then(Value::as_str)
        .filter(|n| !n.is_empty() && !n.chars().any(|c| c.is_whitespace() || c.is_control()))?;
    let args = v.get("arguments").and_then(Value::as_array);
    Some(Prompt {
        name: name.to_string(),
        description: s(v, "description")
            .or_else(|| s(v, "title"))
            .unwrap_or_default(),
        args: args
            .into_iter()
            .flatten()
            .filter_map(|a| {
                Some(PromptArg {
                    name: s(a, "name").filter(|n| !n.is_empty())?,
                    description: s(a, "description").unwrap_or_default(),
                    required: a.get("required").and_then(Value::as_bool) == Some(true),
                })
            })
            .collect(),
    })
}

impl McpClient {
    /// Did the server declare `capabilities.prompts`?
    pub fn has_prompts(&self) -> bool {
        self.caps.prompts
    }

    /// `prompts/list`, every page up to the [`PAGES`] bound `tools/list` has,
    /// so a cursor that never ends cannot hold the call (nor can one that
    /// repeats); what was read by then is returned, one per name, and kept
    /// for [`Self::cached_prompts`].
    pub fn list_prompts(&mut self) -> Result<Vec<Prompt>, String> {
        let mut out: Vec<Prompt> = Vec::new();
        let mut cursor: Option<String> = None;
        for _ in 0..PAGES {
            let params = cursor.clone().map_or(json!({}), |c| json!({"cursor": c}));
            let r = self.request("prompts/list", params)?;
            let page = r.get("prompts").and_then(Value::as_array);
            for p in page.into_iter().flatten().filter_map(parse) {
                if !out.iter().any(|o| o.name == p.name) {
                    out.push(p);
                }
            }
            let next = r
                .get("nextCursor")
                .and_then(Value::as_str)
                .map(str::to_string);
            // No cursor, or the one just used again: a server that loops.
            if next.is_none() || next == cursor {
                break;
            }
            cursor = next;
        }
        self.caps.listed = Some(out.clone());
        Ok(out)
    }

    /// The prompts last listed, or `None` when none were or the server said
    /// they changed. Never calls the server.
    pub fn cached_prompts(&mut self) -> Option<&[Prompt]> {
        self.hear_pending();
        self.caps.listed.as_deref()
    }

    /// `prompts/get` → the `messages` as the server sent them. MCP prompt
    /// arguments are strings only, which is all a typed line can carry.
    pub fn get_prompt(
        &mut self,
        name: &str,
        args: &Map<String, Value>,
    ) -> Result<Vec<Value>, String> {
        let r = self.request("prompts/get", json!({"name": name, "arguments": args}))?;
        Ok(r.get("messages")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default())
    }
}

#[cfg(test)]
#[path = "prompts_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "promptsafe_tests.rs"]
mod safe_tests;
