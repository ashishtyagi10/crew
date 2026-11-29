//! Listing hardening: names that cannot be typed, control chars, a cursor
//! that repeats, and the kept listing a `list_changed` notice clears.
#![cfg(unix)]
use std::collections::BTreeMap;

use serde_json::{json, Value};

use crate::mcp::{McpClient, ServerConfig};

fn canned(tag: &str, lines: &[Value]) -> ServerConfig {
    let path = std::env::temp_dir().join(format!("crew-mcp-ps-{tag}-{}.jsonl", std::process::id()));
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

fn head() -> Vec<Value> {
    vec![
        json!({"jsonrpc": "2.0", "id": 0, "error": {"code": -32601, "message": "no"}}),
        ok(
            1,
            json!({"protocolVersion": "2025-06-18", "capabilities": {"prompts": {}}, "serverInfo": {"name": "f"}}),
        ),
    ]
}

fn named(n: &str) -> Value {
    json!({"name": n})
}

#[test]
fn a_name_with_whitespace_or_a_control_char_is_skipped() {
    let mut lines = head();
    let bad = [
        "two words",
        "tab\tbed",
        "esc\u{1b}[2J",
        "cr\rname",
        "nl\nname",
        "",
    ];
    let mut page: Vec<Value> = bad.iter().map(|n| named(n)).collect();
    page.push(named("fine"));
    lines.push(ok(2, json!({"prompts": page})));
    let mut c = McpClient::connect(&canned("names", &lines)).unwrap();
    let l = c.list_prompts().unwrap();
    assert_eq!(l.len(), 1, "{l:?}");
    assert_eq!(l[0].name, "fine");
}

#[test]
fn control_chars_are_stripped_from_descriptions_and_argument_text() {
    let p = json!({"name": "p", "description": "Review\r\u{1b}[2Jit.\nSecond.",
        "arguments": [{"name": "fi\u{1b}le", "description": "wh\ric\u{7}h", "required": true},
            {"name": "\u{1b}"}]});
    let mut lines = head();
    lines.push(ok(2, json!({"prompts": [p]})));
    let mut c = McpClient::connect(&canned("ctrl", &lines)).unwrap();
    let l = c.list_prompts().unwrap();
    assert_eq!(l[0].description.lines().next(), Some("Review[2Jit."));
    assert_eq!(
        l[0].args.len(),
        1,
        "an argument with no name left is dropped"
    );
    assert_eq!(l[0].args[0].name, "file");
    assert_eq!(l[0].args[0].description, "which");
}

#[test]
fn a_repeated_cursor_stops_the_walk_and_names_are_deduped() {
    let mut lines = head();
    lines.push(ok(2, json!({"prompts": [named("a")], "nextCursor": "c"})));
    lines.push(ok(
        3,
        json!({"prompts": [named("a"), named("b")], "nextCursor": "c"}),
    ));
    lines.push(ok(
        4,
        json!({"prompts": [named("never")], "nextCursor": "c"}),
    ));
    let mut c = McpClient::connect(&canned("same", &lines)).unwrap();
    let l = c.list_prompts().unwrap();
    let names: Vec<&str> = l.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["a", "b"]);
}

#[test]
fn a_listing_is_kept_and_a_list_changed_notice_clears_it() {
    let note = json!({"jsonrpc": "2.0", "method": "notifications/prompts/list_changed"});
    let mut lines = head();
    lines.extend([ok(2, json!({"prompts": [named("a")]})), note]);
    let mut c = McpClient::connect(&canned("kept", &lines)).unwrap();
    c.list_prompts().unwrap();
    for _ in 0..40 {
        // The notice is read off the pipe between requests.
        if c.cached_prompts().is_none() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("the cache survived prompts/list_changed");
}
