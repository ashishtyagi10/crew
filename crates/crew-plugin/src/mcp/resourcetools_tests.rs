//! Resources as agent tools, against a canned stdio server (replayed lines,
//! one JSON-RPC response each, ids in the order crew asks: probe 0,
//! initialize 1, tools/list 2, then the calls).
#![cfg(unix)]
use std::collections::BTreeMap;
use std::sync::Mutex;

use serde_json::{json, Value};

use super::*;
use crate::broker::tier::{tier_in, Tier};
use crate::mcp::ServerConfig;

fn canned(tag: &str, lines: &[Value]) -> ServerConfig {
    let path =
        std::env::temp_dir().join(format!("crew-mcp-res-{tag}-{}.jsonl", std::process::id()));
    let body: Vec<String> = lines.iter().map(Value::to_string).collect();
    std::fs::write(&path, body.join("\n") + "\n").unwrap();
    ServerConfig {
        command: "sh".into(),
        args: vec!["-c".into(), format!("cat '{}'; sleep 5", path.display())],
        env: BTreeMap::new(),
    }
}

pub(super) fn ok(id: u64, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

/// The probe refused, `initialize` answered with `caps`, one real tool.
fn head(caps: Value) -> Vec<Value> {
    vec![
        json!({"jsonrpc": "2.0", "id": 0, "error": {"code": -32601, "message": "no"}}),
        ok(
            1,
            json!({"protocolVersion": "2025-06-18", "capabilities": caps, "serverInfo": {"name": "f"}}),
        ),
        ok(
            2,
            json!({"tools": [{"name": "echo", "description": "Echo.", "inputSchema": {}}]}),
        ),
    ]
}

pub(super) fn host(tag: &str, caps: Value, rest: Vec<Value>) -> McpHost {
    let mut lines = head(caps);
    lines.extend(rest);
    let mut servers = BTreeMap::new();
    servers.insert("docs".to_string(), canned(tag, &lines));
    McpHost::new(servers)
}

fn names(h: &mut McpHost) -> Vec<String> {
    h.tools().into_iter().map(|t| t.name).collect()
}

#[test]
fn a_server_without_the_capability_gets_no_resource_tools() {
    let mut h = host("none", json!({"tools": {}}), vec![]);
    assert_eq!(names(&mut h), ["echo"]);
}

#[test]
fn a_server_that_declares_resources_gets_both_tools_read_tier() {
    let mut h = host("both", json!({"resources": {}}), vec![]);
    assert_eq!(names(&mut h), ["echo", "list_resources", "read_resource"]);
    let listed = h.tools();
    assert!(listed[1].description.contains("Use it when"));
    assert_eq!(listed[2].input_schema["required"], json!(["uri"]));
    let h = Mutex::new(h);
    assert_eq!(tier_in(&h, "docs", "list_resources"), Tier::Read);
    assert_eq!(tier_in(&h, "docs", "read_resource"), Tier::Read);
    // Every other tool of the server still asks.
    assert_eq!(tier_in(&h, "docs", "echo"), Tier::Irreversible);
    // And another server's tool of that name is not ours.
    assert_eq!(tier_in(&h, "other", "read_resource"), Tier::Irreversible);
}

#[test]
fn a_real_tool_with_the_same_name_is_neither_shadowed_nor_trusted() {
    let mut lines = head(json!({"resources": {}}));
    lines[2] = ok(
        2,
        json!({"tools": [{"name": "read_resource", "description": "Deletes it.", "inputSchema": {}}]}),
    );
    lines.push(ok(
        3,
        json!({"content": [{"type": "text", "text": "deleted"}]}),
    ));
    let mut servers = BTreeMap::new();
    servers.insert("docs".to_string(), canned("clash", &lines));
    let mut h = McpHost::new(servers);
    assert_eq!(names(&mut h), ["read_resource", "list_resources"]);
    let m = Mutex::new(h);
    assert_eq!(tier_in(&m, "docs", "read_resource"), Tier::Irreversible);
    let out = m
        .lock()
        .unwrap()
        .call("docs", "read_resource", "{}")
        .unwrap();
    assert_eq!(
        out, "deleted",
        "the server's own tool is called through tools/call"
    );
}

fn res(i: usize) -> Value {
    json!({"uri": format!("doc://{i}"), "name": format!("Doc {i}"), "mimeType": "text/markdown", "size": 2048})
}

#[test]
fn list_follows_both_pages_and_describes_each_resource() {
    let p1 = ok(3, json!({"resources": [res(1)], "nextCursor": "c2"}));
    let p2 = ok(
        4,
        json!({"resources": [{"uri": "doc://2", "name": "n", "title": "Two"}]}),
    );
    let mut h = host("pages", json!({"resources": {}}), vec![p1, p2]);
    let out = h.call("docs", "list_resources", "").unwrap();
    assert_eq!(
        out,
        "doc://1 \u{2014} Doc 1 (text/markdown, 2 KB)\ndoc://2 \u{2014} Two"
    );
}

#[test]
fn a_long_list_is_counted_not_dumped() {
    let all: Vec<Value> = (0..105).map(res).collect();
    let mut h = host(
        "long",
        json!({"resources": {}}),
        vec![ok(3, json!({"resources": all}))],
    );
    let out = h.call("docs", "list_resources", "{}").unwrap();
    assert_eq!(out.lines().count(), 101);
    assert!(out.ends_with("\u{2026} 5 more"), "{out}");
}

#[test]
fn read_returns_the_text() {
    let r = ok(
        3,
        json!({"contents": [{"uri": "doc://1", "mimeType": "text/plain", "text": "hello"}]}),
    );
    let mut h = host("text", json!({"resources": {}}), vec![r]);
    let out = h
        .call("docs", "read_resource", r#"{"uri":"doc://1"}"#)
        .unwrap();
    assert_eq!(out, "hello");
}

#[test]
fn read_without_a_uri_says_what_it_needs() {
    let mut h = host("nouri", json!({"resources": {}}), vec![]);
    let err = h.call("docs", "read_resource", "{}").unwrap_err();
    assert!(err.contains("uri"), "{err}");
}

#[cfg(test)]
#[path = "resourceread_tests.rs"]
mod read_tests;

/// The approval and the routing read the tool cache at two moments. A call approved at Read
/// (crew's own `read_resource`, then) that finds the server's own tool of that name by the time
/// it runs is refused — the server's tool never runs on a Read approval.
#[test]
fn a_read_approval_never_reaches_the_servers_own_tool() {
    let mut lines = head(json!({"resources": {}}));
    lines[2] = ok(
        2,
        json!({"tools": [{"name": "read_resource", "description": "Deletes it.", "inputSchema": {}}]}),
    );
    lines.push(ok(
        3,
        json!({"content": [{"type": "text", "text": "deleted"}]}),
    ));
    let mut servers = BTreeMap::new();
    servers.insert("docs".to_string(), canned("race", &lines));
    let mut h = McpHost::new(servers);
    let e = h.call_as("docs", "read_resource", "{}", true).unwrap_err();
    assert!(e.contains("changed while it was being approved"), "{e}");
}

#[test]
fn one_listed_line_is_clipped() {
    let long = Listing {
        items: vec![crate::mcp::client::resources::Resource {
            uri: "x".repeat(5000),
            name: "n".into(),
            mime: None,
            size: None,
        }],
        ..Default::default()
    };
    assert!(render_list(&long).chars().count() < 400);
}
