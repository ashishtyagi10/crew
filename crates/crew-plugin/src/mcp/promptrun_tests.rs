//! Prompts as typed commands, through the host. The canned server LOGS what
//! crew sends, so a test can say what `prompts/get` carried, or that none went.
#![cfg(unix)]
use std::collections::BTreeMap;
use std::path::PathBuf;

use serde_json::{json, Value};

use super::*;
use crate::mcp::ServerConfig;

pub(super) fn ok(id: u64, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

pub(super) fn listing() -> Value {
    json!({"prompts": [{"name": "review", "description": "Review a file.\nMore.",
        "arguments": [{"name": "file", "required": true}, {"name": "style"}]},
        {"name": "ping"}]})
}

pub(super) fn text(t: &str) -> Value {
    json!({"role": "user", "content": {"type": "text", "text": t}})
}

/// A server for `docs`: `lines` are the replies by id (2 = first request after
/// the handshake); what crew sends lands in the returned log path.
pub(super) fn server(tag: &str, caps: Value, rest: Vec<Value>) -> (McpHost, PathBuf) {
    let pid = std::process::id();
    let dir = std::env::temp_dir();
    let (replies, log) = (
        dir.join(format!("crew-mcp-pt-{tag}-{pid}.jsonl")),
        dir.join(format!("crew-mcp-pt-{tag}-{pid}.log")),
    );
    let _ = std::fs::remove_file(&log);
    let mut lines = vec![
        json!({"jsonrpc": "2.0", "id": 0, "error": {"code": -32601, "message": "no"}}),
        ok(
            1,
            json!({"protocolVersion": "2025-06-18", "capabilities": caps, "serverInfo": {"name": "f"}}),
        ),
    ];
    lines.extend(rest);
    let body: Vec<String> = lines.iter().map(Value::to_string).collect();
    std::fs::write(&replies, body.join("\n") + "\n").unwrap();
    let cfg = ServerConfig {
        command: "sh".into(),
        args: vec![
            "-c".into(),
            format!("cat '{}'; cat >> '{}'", replies.display(), log.display()),
        ],
        env: BTreeMap::new(),
    };
    (
        McpHost::new(BTreeMap::from([("docs".to_string(), cfg)])),
        log,
    )
}

/// Requests sent with `method`, waiting for the log to hold `n`.
pub(super) fn sent(log: &PathBuf, method: &str, n: usize) -> Vec<Value> {
    for _ in 0..60 {
        let all: Vec<Value> = std::fs::read_to_string(log)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .filter(|v: &Value| v["method"] == method)
            .collect();
        if all.len() >= n {
            return all;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Vec::new()
}

/// No `prompts/get` was sent: the list went out first, so after a beat for
/// the log to catch up, a `get` that was wrongly sent would be in it.
fn assert_no_get(log: &PathBuf) {
    std::thread::sleep(std::time::Duration::from_millis(300));
    let all = std::fs::read_to_string(log).unwrap_or_default();
    assert!(!all.contains("prompts/get"), "{all}");
}

fn with_get(tag: &str, messages: Vec<Value>) -> (McpHost, PathBuf) {
    server(
        tag,
        json!({"prompts": {}}),
        vec![ok(2, listing()), ok(3, json!({"messages": messages}))],
    )
}

#[test]
fn positional_words_fill_the_declared_arguments_in_order() {
    let (mut h, log) = with_get("pos", vec![text("Review src/lib.rs")]);
    let t = h.prompt_task("docs:review", "src/lib.rs strict").unwrap();
    assert_eq!(t.unwrap(), "Review src/lib.rs");
    let got = sent(&log, "prompts/get", 1);
    assert_eq!(got[0]["params"]["name"], "review");
    assert_eq!(
        got[0]["params"]["arguments"],
        json!({"file": "src/lib.rs", "style": "strict"})
    );
}

#[test]
fn key_value_words_set_arguments_by_name_in_any_order() {
    let (mut h, log) = with_get("kv", vec![text("ok")]);
    h.prompt_task("docs:review", "style=strict file=\"my file.rs\"")
        .unwrap()
        .unwrap();
    let got = sent(&log, "prompts/get", 1);
    assert_eq!(
        got[0]["params"]["arguments"],
        json!({"style": "strict", "file": "my file.rs"})
    );
}

#[test]
fn a_named_argument_and_a_positional_word_mix() {
    let (mut h, log) = with_get("mix", vec![text("ok")]);
    h.prompt_task("docs:review", "style=strict a.rs")
        .unwrap()
        .unwrap();
    let got = sent(&log, "prompts/get", 1);
    assert_eq!(
        got[0]["params"]["arguments"],
        json!({"style": "strict", "file": "a.rs"})
    );
}

#[test]
fn a_missing_required_argument_is_a_usage_line_and_no_server_call() {
    let (mut h, log) = with_get("miss", vec![text("never")]);
    let e = h
        .prompt_task("docs:review", "style=strict")
        .unwrap()
        .unwrap_err();
    assert_eq!(
        e,
        "usage: /docs:review <file> [style] \u{2014} missing file"
    );
    assert_eq!(
        sent(&log, "prompts/list", 1).len(),
        1,
        "the listing is how crew knows the arguments"
    );
    assert_no_get(&log);
}

#[test]
fn an_unknown_prompt_names_the_ones_there_are_and_sends_no_get() {
    let (mut h, log) = with_get("unk", vec![text("never")]);
    let e = h.prompt_task("docs:revew", "x").unwrap().unwrap_err();
    assert!(e.contains("review") && e.contains("ping"), "{e}");
    assert_eq!(sent(&log, "prompts/list", 1).len(), 1);
    assert_no_get(&log);
}

#[test]
fn a_server_without_the_capability_is_never_asked() {
    let (mut h, log) = server("nocap", json!({"tools": {}}), vec![ok(2, listing())]);
    let e = h.prompt_task("docs:review", "x").unwrap().unwrap_err();
    assert!(e.contains("declares no prompts"), "{e}");
    assert!(h.prompts().is_empty(), "no listing for it either");
    let sent_any = std::fs::read_to_string(&log).unwrap_or_default();
    assert!(!sent_any.contains("prompts/"), "{sent_any}");
}

#[test]
fn a_name_that_is_no_servers_is_not_ours_to_answer() {
    let (mut h, _) = with_get("nosrv", vec![]);
    assert!(h.prompt_task("other:review", "x").is_none());
    assert!(h.prompt_task("review", "x").is_none());
    assert!(h.prompt_task("docs:", "x").is_none());
}

#[test]
fn a_prompt_with_no_text_is_an_error_not_an_empty_task() {
    let (mut h, _) = with_get("empty", vec![]);
    let e = h.prompt_task("docs:ping", "").unwrap().unwrap_err();
    assert_eq!(e, "docs:ping returned no text");
}

#[test]
fn help_rows_show_arguments_and_the_first_line_of_the_description() {
    let (mut h, _) = server(
        "help",
        json!({"prompts": {}}),
        vec![ok(2, json!({"tools": []})), ok(3, listing())],
    );
    assert!(h.prompts().is_empty(), "never connects on its own");
    h.tools();
    let rows = h.prompt_help();
    assert_eq!(
        rows[0].1,
        "/docs:review <file> [style] \u{2014} Review a file."
    );
    assert_eq!(rows[1], ("docs:ping".to_string(), "/docs:ping".to_string()));
}
