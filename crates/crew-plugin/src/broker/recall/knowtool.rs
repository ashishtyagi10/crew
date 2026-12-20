//! `sys:know`, the model's way to ask crew's project memory (`know`) about
//! one thing that came up. It reads the graph and writes nothing, so it is a
//! read by tier (`tier::sys_tier`) and never asks.
use crate::mcp::McpTool;

use super::super::super::SharedRecall;

/// The tool as the model sees it.
pub(crate) fn tool() -> McpTool {
    McpTool {
        server: "sys".into(),
        name: "know".into(),
        description: "ask crew's project memory what it knows about an issue, person, repo, file or topic that came up: earlier turns, files, status. Read-only: {\"name\": \"o/r#12\"}".into(),
        input_schema: serde_json::json!({
            "type": "object",
            "properties": {
                "name": {
                    "type": "string",
                    "description": "an issue (o/r#12 or #12), repo (o/r), @handle, email, file path or name, or a topic word",
                },
            },
            "required": ["name"],
        }),
    }
}

/// Run one call against the session's graph.
pub(crate) fn call(r: &SharedRecall, args: &str) -> Result<String, String> {
    let v: serde_json::Value = serde_json::from_str(args.trim())
        .map_err(|e| format!("arguments are not valid JSON: {e}"))?;
    match v.get("name").and_then(|n| n.as_str()).map(str::trim) {
        Some(n) if !n.is_empty() => Ok(super::know(r, n)),
        _ => Err("sys:know needs \"name\": an issue, repo, @handle, file or topic".into()),
    }
}

#[cfg(test)]
#[path = "knowtool_tests.rs"]
mod tests;
