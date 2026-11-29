//! The client half of prompts against a canned stdio server (one response line
//! per request, ids in the order crew asks: probe 0, initialize 1, then calls).
#![cfg(unix)]
use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::mcp::{McpClient, ServerConfig};

fn canned(tag: &str, lines: &[Value]) -> ServerConfig {
    let path = std::env::temp_dir().join(format!("crew-mcp-pr-{tag}-{}.jsonl", std::process::id()));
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
    ]
}

fn prompt(i: usize) -> Value {
    json!({"name": format!("p{i}"), "description": format!("Prompt {i}"),
        "arguments": [{"name": "file", "description": "which", "required": true}, {"name": "style"}]})
}

#[test]
fn a_listing_follows_the_cursor_and_reads_arguments() {
    let mut lines = head(json!({"prompts": {}}));
    lines.push(ok(2, json!({"prompts": [prompt(1)], "nextCursor": "c2"})));
    lines.push(ok(3, json!({"prompts": [prompt(2)]})));
    let mut c = McpClient::connect(&canned("pages", &lines)).unwrap();
    assert!(c.has_prompts());
    let l = c.list_prompts().unwrap();
    assert_eq!(
        l.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
        ["p1", "p2"]
    );
    assert_eq!(l[0].description, "Prompt 1");
    assert_eq!(l[0].args.len(), 2);
    assert!(l[0].args[0].required && !l[0].args[1].required);
}

#[test]
fn a_cursor_that_never_ends_stops_at_the_page_bound() {
    let mut lines = head(json!({"prompts": {}}));
    for id in 2..30 {
        lines.push(ok(
            id,
            json!({"prompts": [prompt(id as usize)], "nextCursor": format!("c{id}")}),
        ));
    }
    let mut c = McpClient::connect(&canned("loop", &lines)).unwrap();
    assert_eq!(
        c.list_prompts().unwrap().len(),
        20,
        "the same 20 pages tools/list reads"
    );
}

#[test]
fn only_a_server_that_declares_prompts_has_them() {
    let none = McpClient::connect(&canned("none", &head(json!({"tools": {}})))).unwrap();
    assert!(!none.has_prompts());
    let res = McpClient::connect(&canned("res", &head(json!({"resources": {}})))).unwrap();
    assert!(
        res.has_resources() && !res.has_prompts(),
        "one capability is not the other"
    );
}

#[test]
fn a_modern_server_declares_prompts_in_discover() {
    let discover = ok(
        0,
        json!({"supportedVersions": ["2026-07-28"], "capabilities": {"prompts": {}}}),
    );
    let c = McpClient::connect(&canned("modern", &[discover])).unwrap();
    assert!(c.has_prompts() && !c.has_resources());
}

#[test]
fn a_list_changed_notice_neither_errors_nor_hides_the_new_list() {
    let note = json!({"jsonrpc": "2.0", "method": "notifications/prompts/list_changed"});
    let mut lines = head(json!({"prompts": {"listChanged": true}}));
    lines.extend([note, ok(2, json!({"prompts": [prompt(1)]}))]);
    let mut c = McpClient::connect(&canned("note", &lines)).unwrap();
    assert_eq!(c.list_prompts().unwrap().len(), 1);
    assert!(!c.take_tools_changed(), "not a tools change");
}

#[test]
fn a_nameless_prompt_is_skipped() {
    let mut lines = head(json!({"prompts": {}}));
    lines.push(ok(
        2,
        json!({"prompts": [{"description": "no name"}, prompt(1)]}),
    ));
    let mut c = McpClient::connect(&canned("nameless", &lines)).unwrap();
    assert_eq!(c.list_prompts().unwrap().len(), 1);
}
