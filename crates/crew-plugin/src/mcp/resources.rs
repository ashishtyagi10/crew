//! The client half of MCP resources: whether a server declared them, and the
//! `resources/list` and `resources/read` requests.
//!
//! Many servers (docs, database schemas, issue trackers) ship their value as
//! resources rather than tools, and a client that only speaks `tools/*` never
//! shows the model any of it. What the agent sees is built from these in
//! `resourcetools.rs`.
use serde_json::{json, Value};

use super::version::{self, Probe};
use super::{McpClient, PAGES};

/// One entry of `resources/list`.
#[derive(Debug, Clone, PartialEq)]
pub struct Resource {
    pub uri: String,
    /// `title` when the server gave one, else `name`.
    pub name: String,
    pub mime: Option<String>,
    pub size: Option<u64>,
}

/// Every resource read, and whether the page bound stopped the walk early.
#[derive(Debug, Default, PartialEq)]
pub struct Listing {
    pub items: Vec<Resource>,
    pub cut: bool,
}

/// What a server declared in `capabilities` that crew acts on beyond tools.
/// One struct, so a third kind needs no new field on the client.
#[derive(Debug, Default, Clone)]
pub struct Caps {
    pub resources: bool,
    pub prompts: bool,
    /// The last `prompts/list` (`prompts.rs`); `/help` reads it, never asks.
    pub listed: Option<Vec<super::prompts::Prompt>>,
}

/// True when `result.capabilities.<kind>` is present: the server's own
/// say-so, so a server without it never gets resource tools or prompt calls.
fn declares(result: &Value, kind: &str) -> bool {
    result
        .get("capabilities")
        .and_then(|c| c.get(kind))
        .is_some_and(|r| !r.is_null())
}

impl McpClient {
    /// Read the probe's reply for its capabilities, then classify it. A modern
    /// server states them in `server/discover`; a legacy one answers in
    /// `initialize`, which overwrites this (see [`Self::declare`]).
    pub(super) fn declared(&mut self, reply: Result<&Value, &Value>) -> Probe {
        if let Ok(r) = reply {
            self.declare(r);
        }
        version::classify(reply)
    }

    /// Record whether the handshake result declared `resources` / `prompts`.
    pub(super) fn declare(&mut self, result: &Value) {
        self.caps.resources = declares(result, "resources");
        self.caps.prompts = declares(result, "prompts");
    }

    /// Did the server declare `capabilities.resources`?
    pub fn has_resources(&self) -> bool {
        self.caps.resources
    }

    /// `resources/list`, every page up to the same [`PAGES`] bound `tools/list`
    /// has, so a cursor that never ends cannot hold the call.
    pub fn list_resources(&mut self) -> Result<Listing, String> {
        let mut out = Listing::default();
        let mut cursor: Option<String> = None;
        for _ in 0..PAGES {
            let params = cursor.map_or(json!({}), |c| json!({"cursor": c}));
            let r = self.request("resources/list", params)?;
            for v in r
                .get("resources")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
                let Some(uri) = s("uri") else { continue };
                out.items.push(Resource {
                    name: s("title").or_else(|| s("name")).unwrap_or_default(),
                    mime: s("mimeType"),
                    size: v.get("size").and_then(Value::as_u64),
                    uri,
                });
            }
            cursor = r
                .get("nextCursor")
                .and_then(Value::as_str)
                .map(str::to_string);
            if cursor.is_none() {
                return Ok(out);
            }
        }
        out.cut = true;
        Ok(out)
    }

    /// `resources/read` → its `contents` blocks, as the server sent them.
    pub fn read_resource(&mut self, uri: &str) -> Result<Vec<Value>, String> {
        let r = self.request("resources/read", json!({"uri": uri}))?;
        Ok(r.get("contents")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default())
    }
}

#[cfg(test)]
#[path = "resources_tests.rs"]
mod tests;
