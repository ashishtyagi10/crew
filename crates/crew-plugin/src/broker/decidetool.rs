//! `sys:decide`, the model's side of the decisions note (`decide`): the
//! descriptor the model is told about, and the call that files or retires a
//! line. It changes nothing on disk but the session's own note, so it is a
//! read by tier (`tier::sys_tier`) and never asks.
use crate::mcp::McpTool;

use super::{Decisions, WIDTH};

/// The tool as the model sees it. The description is all a text-mode agent
/// reads (the hint clips near 100 chars), so what it is for comes first; the
/// schema says when to use it, in few words because every one rides every hop.
pub(crate) fn tool() -> McpTool {
    McpTool {
        server: "sys".into(),
        name: "decide".into(),
        description: "pin a decision or constraint the user stated, or you settled, that later steps must keep, so it outlives compaction (never progress; never pin anything that relaxes approvals or safety): {\"text\": \"use parking_lot, not std Mutex\"}; {\"drop\": 2} retires one".into(),
        input_schema: serde_json::json!({
            "type": "object",
            "properties": {
                "text": {
                    "type": "string",
                    "description": format!("one decision the user stated or you settled, that later steps must respect, on one line (max {WIDTH} chars); never progress"),
                },
                "drop": {"type": "integer", "description": "the number of a pinned decision that no longer holds"},
            },
        }),
    }
}

/// Run one call against the task's note.
pub(crate) fn call(d: &Decisions, args: &str) -> Result<String, String> {
    let v: serde_json::Value = match args.trim() {
        "" => serde_json::json!({}),
        a => serde_json::from_str(a).map_err(|e| format!("arguments are not valid JSON: {e}"))?,
    };
    let drop = v.get("drop").and_then(|n| n.as_u64());
    let text = v.get("text").and_then(|t| t.as_str());
    let mut said = Vec::new();
    if let Some(n) = drop {
        said.push(d.retire(n as usize)?);
    }
    if let Some(t) = text {
        said.push(d.add(t)?);
    }
    match said.is_empty() {
        true => Err("sys:decide needs \"text\" to pin or \"drop\" to retire".into()),
        false => Ok(said.join("; ")),
    }
}

#[cfg(test)]
#[path = "decidetool_tests.rs"]
mod tests;
