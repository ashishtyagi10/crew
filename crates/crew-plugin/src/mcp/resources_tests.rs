//! The client half: capability from either handshake, the notice ignored,
//! and the page bound. A canned stdio server, one response line per request.
#![cfg(unix)]
use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::mcp::{McpClient, ServerConfig};

fn canned(tag: &str, lines: &[Value]) -> ServerConfig {
    let path = std::env::temp_dir().join(format!("crew-mcp-rc-{tag}-{}.jsonl", std::process::id()));
    let body: Vec<String> = lines.iter().map(Value::to_string).collect();
    std::fs::write(&path, body.join("\n") + "\n").unwrap();
    ServerConfig {
        command: "sh".into(),
        args: vec!["-c".into(), format!("cat '{}'; sleep 5", path.display())],
        env: BTreeMap::new(),
    }
}

fn ok(id: u64, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn head(caps: Value) -> Vec<Value> {
    vec![
        json!({"jsonrpc": "2.0", "id": 0, "error": {"code": -32601, "message": "no"}}),
        ok(
            1,
            json!({"protocolVersion": "2025-06-18", "capabilities": caps, "serverInfo": {"name": "f"}}),
        ),
        ok(2, json!({"tools": []})),
    ]
}

fn res(i: usize) -> Value {
    json!({"uri": format!("doc://{i}"), "name": format!("Doc {i}")})
}

#[test]
fn a_list_changed_notice_is_ignored() {
    let note = json!({"jsonrpc": "2.0", "method": "notifications/resources/list_changed"});
    let r = ok(3, json!({"resources": [res(1)]}));
    let mut lines = head(json!({"resources": {"listChanged": true}}));
    lines.extend([note, r]);
    let mut c = McpClient::connect(&canned("note", &lines)).unwrap();
    assert!(c.has_resources());
    c.tools().unwrap();
    assert_eq!(c.list_resources().unwrap().items.len(), 1);
    assert!(!c.take_tools_changed(), "not a tools change, and no error");
}

#[test]
fn a_cursor_that_never_ends_stops_at_the_page_bound() {
    let mut lines = head(json!({"resources": {}}));
    for id in 3..30 {
        lines.push(ok(
            id,
            json!({"resources": [res(id as usize)], "nextCursor": "again"}),
        ));
    }
    let mut c = McpClient::connect(&canned("loop", &lines)).unwrap();
    c.tools().unwrap();
    let l = c.list_resources().unwrap();
    assert!(l.cut);
    assert_eq!(l.items.len(), 20, "the same 20 pages tools/list reads");
}

#[test]
fn a_modern_server_declares_resources_in_discover() {
    let discover = ok(
        0,
        json!({"supportedVersions": ["2026-07-28"], "capabilities": {"resources": {}}}),
    );
    let c = McpClient::connect(&canned("modern", &[discover])).unwrap();
    assert!(c.has_resources());
}
