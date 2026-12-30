//! A task whose model died after a tool ran, through the real broker binary: the receipt of what
//! it changed says `failed`, as the reply above it does. It used to be headed exactly like a
//! finished one, and the reason sat in a card the reader may have scrolled past.
mod common;
use common::oauthstub::{chat_reply, serve};
use common::{messages, run_broker, seed_specialists, unique_dir};

const SEND: &str = r#"{"type":"send","channel":"crew","text":"@planner add a greeting"}"#;

/// One run against a stub provider that asks for `tool` first and answers `then` once it has the
/// tool's result. Every message, `(sender, text)`.
fn run(tag: &str, tool: (&str, &str), then: (u16, String)) -> Vec<(String, String)> {
    let dir = unique_dir(tag);
    let home = unique_dir(&format!("{tag}-home"));
    seed_specialists(&dir, &["planner"]);
    for args in [
        &["init", "-q"][..],
        &["config", "user.email", "t@t"],
        &["config", "user.name", "t"],
    ] {
        let git = std::process::Command::new("git")
            .args(args)
            .current_dir(&dir)
            .status();
        assert!(git.unwrap().success());
    }
    std::fs::write(dir.join("f.txt"), "a\n").unwrap();
    let call = serde_json::json!({
        "choices": [{"finish_reason": "tool_calls", "message": {
            "role": "assistant",
            "content": "Now let me run the tests:",
            "tool_calls": [{"id": "c1", "type": "function",
                "function": {"name": tool.0, "arguments": tool.1}}],
        }}],
        "usage": {"prompt_tokens": 10, "completion_tokens": 10}
    })
    .to_string();
    let stub = serve(move |_, body| match body.contains(r#""role":"tool""#) {
        true => then.clone(),
        false => (200, call.clone()),
    });
    let env = [
        // The developer's own playbooks and spend ledger stay out of it.
        ("HOME", home.to_str().unwrap()),
        ("DASHSCOPE_API_KEY", "sk-decoy-not-a-real-key"),
        ("CREW_DASHSCOPE_BASE_URL", stub.base.as_str()),
        // `git` on PATH, or nothing is measured and nothing is said.
        ("PATH", "/usr/bin:/bin"),
    ];
    messages(&run_broker(&dir, &env, &[SEND]))
}

const WRITE: (&str, &str) = ("sys__write_file", r#"{"path":"hi.txt","content":"hi\n"}"#);

fn refused() -> (u16, String) {
    (400, r#"{"error":{"message":"no more for you"}}"#.into())
}

/// What smith itself said at the end: receipts and `✗` lines.
fn endings(msgs: &[(String, String)]) -> Vec<&str> {
    let end = |t: &str| t.starts_with("task #") || t.starts_with('\u{2717}');
    msgs.iter()
        .filter(|(s, t)| s == "agent smith" && end(t))
        .map(|(_, t)| t.lines().next().unwrap())
        .collect()
}

#[test]
fn a_model_that_died_after_an_edit_heads_the_receipt_failed() {
    let msgs = run("cut-edit", WRITE, refused());
    let said = endings(&msgs);
    // One line: the reason is the reply's own last line, not told again.
    assert_eq!(said.len(), 1, "{msgs:?}");
    assert!(
        said[0].starts_with("task #1 failed \u{b7} 1 file changed (+1 "),
        "{said:?}"
    );
    assert!(said[0].contains("undo that"), "{said:?}");
}

#[test]
fn a_turn_that_finished_keeps_its_plain_receipt() {
    let msgs = run("cut-whole", WRITE, (200, chat_reply("Added it.\n@done")));
    let said = endings(&msgs);
    assert_eq!(said.len(), 1, "{msgs:?}");
    assert!(
        said[0].starts_with("task #1: 1 file changed (+1 "),
        "{said:?}"
    );
}

/// Nothing changed: the reply already says how it ended, and there is no receipt to head.
#[test]
fn a_model_that_died_with_no_file_changed_adds_no_line() {
    let read = ("sys__read_file", r#"{"path":"f.txt"}"#);
    let msgs = run("cut-read", read, refused());
    let cut = |t: &str| t.contains("the model's next reply failed");
    assert!(msgs.iter().any(|(_, t)| cut(t)), "never cut: {msgs:?}");
    assert_eq!(endings(&msgs), [""; 0], "{msgs:?}");
}
