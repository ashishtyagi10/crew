//! The client half of MCP prompts: `prompts/list` and `prompts/get`.
//!
//! A prompt is a server-authored task template (a code review, a commit
//! message, "explain this table") that a person starts on purpose; Claude Code
//! shows them as `/mcp__server__prompt`, Gemini CLI and Cline likewise. Only
//! a server that DECLARED `capabilities.prompts` is asked, so a tools-only
//! server never sees a `prompts/*` request. What the person types and how the
//! reply runs is `promptrun.rs`.
//!
//! Nothing is cached here: a listing is one local round trip, and a cache
//! would be the one thing `notifications/prompts/list_changed` could make
//! stale. Asking every time makes that notice moot, with nothing to refresh.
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

fn parse(v: &Value) -> Option<Prompt> {
    let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    let args = v.get("arguments").and_then(Value::as_array);
    Some(Prompt {
        name: s(v, "name")?,
        description: s(v, "description")
            .or_else(|| s(v, "title"))
            .unwrap_or_default(),
        args: args
            .into_iter()
            .flatten()
            .filter_map(|a| {
                Some(PromptArg {
                    name: s(a, "name")?,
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
    /// so a cursor that never ends cannot hold the call; what was read by then
    /// is returned.
    pub fn list_prompts(&mut self) -> Result<Vec<Prompt>, String> {
        let mut out = Vec::new();
        let mut cursor: Option<String> = None;
        for _ in 0..PAGES {
            let params = cursor.map_or(json!({}), |c| json!({"cursor": c}));
            let r = self.request("prompts/list", params)?;
            let page = r.get("prompts").and_then(Value::as_array);
            out.extend(page.into_iter().flatten().filter_map(parse));
            cursor = r
                .get("nextCursor")
                .and_then(Value::as_str)
                .map(str::to_string);
            if cursor.is_none() {
                break;
            }
        }
        Ok(out)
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
