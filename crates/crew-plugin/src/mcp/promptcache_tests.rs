//! `/help`'s prompts come from the kept listing: no `prompts/list` for it,
//! one when tools are listed, a fresh one for each prompt command.
#![cfg(unix)]
use serde_json::json;

use super::tests::{listing, ok, sent, server, text};
use super::*;

fn host(tag: &str) -> (McpHost, std::path::PathBuf) {
    server(
        tag,
        json!({"prompts": {}}),
        vec![
            ok(2, json!({"tools": []})),
            ok(3, listing()),
            ok(4, json!({"prompts": [{"name": "fresh"}]})),
            ok(5, json!({"messages": [text("x")]})),
        ],
    )
}

#[test]
fn help_rows_never_send_prompts_list() {
    let (mut h, log) = host("cache-a");
    assert!(h.prompt_help().is_empty(), "nothing connected yet");
    h.tools();
    assert_eq!(
        sent(&log, "prompts/list", 1).len(),
        1,
        "once, after connect"
    );
    for _ in 0..3 {
        assert_eq!(h.prompt_help().len(), 2);
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(sent(&log, "prompts/list", 1).len(), 1, "help asked nobody");
}

#[test]
fn a_prompt_command_refreshes_what_help_shows() {
    let (mut h, log) = host("cache-b");
    h.tools();
    h.prompt_task("docs:fresh", "").unwrap().unwrap();
    assert_eq!(
        sent(&log, "prompts/list", 2).len(),
        2,
        "the command re-lists"
    );
    let rows = h.prompt_help();
    assert_eq!(
        rows,
        [("docs:fresh".to_string(), "/docs:fresh".to_string())]
    );
}
