//! The door: a skill beats an MCP prompt of the same name, a prompt line is
//! never inline, a usage error comes back as one reply, `/help` lists prompts.
#![cfg(unix)]
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use super::*;
use crate::broker::commands::{handle, is_quick};
use crate::mcp::ServerConfig;

fn ok(id: u64, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

/// `tools`: the host will list tools first (reply id 2), shifting the prompt replies.
pub(super) fn host(tag: &str, tools: bool) -> (McpHost, std::path::PathBuf) {
    let dir = std::env::temp_dir();
    let (replies, log) = (
        dir.join(format!("crew-pc-{tag}-{}.jsonl", std::process::id())),
        dir.join(format!("crew-pc-{tag}-{}.log", std::process::id())),
    );
    let _ = std::fs::remove_file(&log);
    let at = if tools { 3 } else { 2 };
    let mut lines = vec![
        json!({"jsonrpc": "2.0", "id": 0, "error": {"code": -32601, "message": "no"}}),
        ok(
            1,
            json!({"protocolVersion": "2025-06-18", "capabilities": {"prompts": {}}, "serverInfo": {"name": "f"}}),
        ),
        ok(
            at,
            json!({"prompts": [{"name": "review", "description": "Review it.",
            "arguments": [{"name": "file", "required": true}]}]}),
        ),
        ok(
            at + 1,
            json!({"messages": [{"role": "user", "content": {"type": "text", "text": "From the server."}}]}),
        ),
    ];
    if tools {
        // Replies are read in the order sent: a reply for a later id would be skipped.
        lines.insert(2, ok(2, json!({"tools": []})));
    }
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

fn skill(name: &str, body: &str) -> Skill {
    crate::broker::skills::parse(&format!("---\nname: {name}\n---\n{body}"), "x", "project")
}

pub(super) fn session_with(h: McpHost) -> Session {
    let mut s = Session::new();
    s.mcp = Arc::new(Mutex::new(h));
    s
}

pub(super) fn reply(s: &mut Session, line: &str) -> String {
    let mut out = Vec::new();
    handle(s, line, &crate::broker::tick::noop_tick_emit(), &mut |ev| {
        if let PluginEvent::Message { text, .. } = ev {
            out.push(text);
        }
        Ok(())
    })
    .unwrap();
    out.join("\n")
}

#[test]
fn a_skill_with_the_same_name_wins_and_the_server_is_never_asked() {
    let (mut h, log) = host("skill", false);
    let skills = [skill("docs:review", "Local playbook.")];
    let t = task_for(&mut h, &skills, "docs:review", "src/a.rs");
    assert_eq!(t.unwrap().unwrap(), "Local playbook.\n\nsrc/a.rs");
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(
        !log.exists(),
        "no connection, so no prompts/list or prompts/get"
    );
}

#[test]
fn without_a_skill_the_server_prompt_runs() {
    let (mut h, _) = host("noskill", false);
    let skills = [skill("other", "x")];
    let t = task_for(&mut h, &skills, "docs:review", "src/a.rs");
    assert_eq!(t.unwrap().unwrap(), "From the server.");
}

#[test]
fn a_name_that_is_neither_is_left_to_the_unknown_construct_reply() {
    let (mut h, _) = host("neither", false);
    assert!(task_for(&mut h, &[], "nope:review", "").is_none());
    let mut s = session_with(host("neither2", false).0);
    let r = reply(&mut s, "/nope:review");
    assert_eq!(r, "unknown construct /nope:review \u{2014} try /help");
}

#[test]
fn a_prompt_line_is_never_run_inline_on_the_stdin_loop() {
    assert!(!is_quick("/docs:review src/a.rs"));
    assert!(is_quick("/help") && is_quick("/nonsense"));
    assert!(is_prompt("docs:review") && !is_prompt("help"));
}

#[test]
fn a_missing_argument_comes_back_as_one_reply_without_routing() {
    let mut s = session_with(host("usage", false).0);
    let r = reply(&mut s, "/docs:review");
    assert_eq!(r, "usage: /docs:review <file> \u{2014} missing file");
}

#[test]
fn help_lists_a_connected_servers_prompts() {
    let (mut h, _) = host("help", true);
    h.tools();
    let s = session_with(h);
    let t = help(&s);
    assert!(
        t.starts_with(crate::broker::commands::HELP),
        "the constructs are untouched"
    );
    assert!(t.contains("/docs:review <file> \u{2014} Review it."), "{t}");
}

#[test]
fn help_without_prompts_is_the_plain_help() {
    let s = Session::new();
    assert_eq!(help(&s), crate::broker::commands::HELP);
}
