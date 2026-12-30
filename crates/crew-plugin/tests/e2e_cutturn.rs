//! A task whose model died after a tool ran, through the real broker binary: the receipt of what
//! it changed says `failed`, as the reply above it does. It used to be headed exactly like a
//! finished one, and the reason sat in a card the reader may have scrolled past.
mod common;
use common::oauthstub::{chat_reply, serve};
use common::{messages, run_broker, seed_specialists, unique_dir};

/// One agent's turn on the relay, and a plain message, which the stub's router sends to the swarm.
const RELAY: &str = r#"{"type":"send","channel":"crew","text":"@planner add a greeting"}"#;
const SWARM: &str = r#"{"type":"send","channel":"crew","text":"add a greeting to the project"}"#;

/// In every request that carries a tool's result.
const RESULT: &str = r#""role":"tool""#;
/// In the last word's request alone: the budget is spent, and no tool is offered.
const LAST_WORD: &str = "Your tool budget is spent";

/// `send`, against a stub provider that asks for `tool` first and answers `then` once it has the
/// tool's result. Every message, `(sender, text)`.
fn run(tag: &str, send: &str, tool: (&str, &str), then: (u16, String)) -> Vec<(String, String)> {
    run_until(tag, send, tool, RESULT, then).0
}

/// [`run`], asking for `tool` until a request holds `until`; and every request's body.
fn run_until(
    tag: &str,
    send: &str,
    tool: (&str, &str),
    until: &'static str,
    then: (u16, String),
) -> (Vec<(String, String)>, Vec<String>) {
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
    // The harness's own stderr file is no work of the task's.
    std::fs::write(dir.join(".gitignore"), "*.log\n").unwrap();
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
    let plan =
        r#"[{"id":0,"title":"Greet","prompt":"write hi.txt","deps":[],"specialty":"writer"}]"#;
    let stub = serve(move |_, body| {
        if body.contains(until) {
            then.clone()
        } else if body.contains("`SHAPE: <reply|") {
            (200, chat_reply("SHAPE: swarm"))
        } else if body.contains("Return ONLY the JSON array") {
            (200, chat_reply(plan))
        } else {
            (200, call.clone())
        }
    });
    let store = home.join("credentials.json");
    let env = [
        // The developer's own playbooks and spend ledger stay out of it.
        ("HOME", home.to_str().unwrap()),
        // Off the project too: a broker that finds no sign-in notes it there mid-task (on CI's
        // Linux it does), and the receipt would count the file as the task's.
        ("CREW_CREDENTIALS_PATH", store.to_str().unwrap()),
        ("DASHSCOPE_API_KEY", "sk-decoy-not-a-real-key"),
        ("CREW_DASHSCOPE_BASE_URL", stub.base.as_str()),
        // `git` on PATH, or nothing is measured and nothing is said.
        ("PATH", "/usr/bin:/bin"),
    ];
    let msgs = messages(&run_broker(&dir, &env, &[send]));
    let seen = stub.seen.lock().unwrap();
    (msgs, seen.iter().map(|(_, body)| body.clone()).collect())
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
    let msgs = run("cut-edit", RELAY, WRITE, refused());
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
fn a_swarm_worker_that_died_after_an_edit_heads_the_receipt_failed() {
    let msgs = run("cut-swarm", SWARM, WRITE, refused());
    let worker = |t: &str| t.starts_with("\u{2717} failed: ");
    assert!(msgs.iter().any(|(_, t)| worker(t)), "no worker: {msgs:?}");
    let said = endings(&msgs);
    assert_eq!(said.len(), 1, "{msgs:?}");
    assert!(
        said[0].starts_with("task #1 failed \u{b7} 1 file changed (+1 "),
        "{said:?}"
    );
}

#[test]
fn a_turn_that_finished_keeps_its_plain_receipt() {
    let msgs = run(
        "cut-whole",
        RELAY,
        WRITE,
        (200, chat_reply("Added it.\n@done")),
    );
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
    let msgs = run("cut-read", RELAY, read, refused());
    let cut = |t: &str| t.contains("the model's next reply failed");
    assert!(msgs.iter().any(|(_, t)| cut(t)), "never cut: {msgs:?}");
    assert_eq!(endings(&msgs), [""; 0], "{msgs:?}");
}

/// The budget ran out and the call that asks for the answer was refused: nobody answered, though
/// the harness has text to hand back. It used to end as a finished turn does.
#[test]
fn a_refused_last_word_heads_the_receipt_failed() {
    let (msgs, _) = run_until("cut-last", RELAY, WRITE, LAST_WORD, refused());
    let why = "failed: tool budget spent (4 rounds), then api error: no more for you";
    assert!(msgs.iter().any(|(_, t)| t.ends_with(why)), "{msgs:?}");
    let said = endings(&msgs);
    assert_eq!(said.len(), 1, "{msgs:?}");
    assert!(said[0].starts_with("task #1 failed \u{b7} "), "{said:?}");
}

#[test]
fn a_swarm_worker_whose_last_word_was_refused_heads_the_receipt_failed() {
    let (msgs, asked) = run_until("cut-swarm-last", SWARM, WRITE, LAST_WORD, refused());
    let said = endings(&msgs);
    assert_eq!(said.len(), 1, "{msgs:?}");
    assert!(said[0].starts_with("task #1 failed \u{b7} "), "{said:?}");
    // The pool is empty and nothing was waiting: no second plan, no second worker.
    assert!(!asked.iter().any(|b| b.contains("REPLAN: ")), "{msgs:?}");
}

/// A last word that came is an answer, spent budget or not.
#[test]
fn a_last_word_that_answered_keeps_the_plain_receipt() {
    let answer = (200, chat_reply("Added it.\n@done"));
    let (msgs, _) = run_until("cut-last-whole", RELAY, WRITE, LAST_WORD, answer);
    let noted = |t: &str| t.contains("[tool budget spent");
    assert!(msgs.iter().any(|(_, t)| noted(t)), "not spent: {msgs:?}");
    let said = endings(&msgs);
    assert_eq!(said.len(), 1, "{msgs:?}");
    assert!(said[0].starts_with("task #1: "), "{said:?}");
}
