//! A `crew exec` run of the real binary in a scratch git project, against a stub provider.
use super::{oauthstub, scratch};
use std::process::Command;

/// The stub's answer that asks for `hi.txt` to be written.
pub fn write_call() -> String {
    writes("hi.txt")
}

pub fn writes(path: &str) -> String {
    let args = serde_json::json!({"path": path, "content": "hi\n"}).to_string();
    serde_json::json!({
        "choices": [{"finish_reason": "tool_calls", "message": {
            "role": "assistant", "content": "writing it",
            "tool_calls": [{"id": "c1", "type": "function", "function": {
                "name": "sys__write_file", "arguments": args}}],
        }}],
        "usage": {"prompt_tokens": 10, "completion_tokens": 10}
    })
    .to_string()
}

/// A git project whose own check is `check`, against a stub provider that says "reply" to the router and
/// `answer(body)` to every other call. `(exit code, stdout, stderr)`.
pub fn exec(
    tag: &str,
    check: &str,
    args: &[&str],
    answer: impl Fn(&str) -> String + Send + 'static,
) -> (Option<i32>, String, String) {
    exec_as("reply", tag, check, args, answer)
}

/// [`exec`], with the router told `shape`.
pub fn exec_as(
    shape: &'static str,
    tag: &str,
    check: &str,
    args: &[&str],
    answer: impl Fn(&str) -> String + Send + 'static,
) -> (Option<i32>, String, String) {
    exec_with(&[], shape, tag, check, args, answer)
}

/// [`exec_as`], with `env` set on top of the clean environment.
pub fn exec_with(
    env: &[(&str, &str)],
    shape: &'static str,
    tag: &str,
    check: &str,
    args: &[&str],
    answer: impl Fn(&str) -> String + Send + 'static,
) -> (Option<i32>, String, String) {
    let d = scratch(tag);
    let home = scratch(&format!("{tag}-home"));
    // git knows nobody here and may not guess, as on a CI runner.
    for args in [
        &["init", "-q"][..],
        &["config", "user.useConfigOnly", "true"],
    ] {
        let git = Command::new("git").args(args).current_dir(&d).status();
        assert!(git.unwrap().success());
    }
    std::fs::create_dir_all(d.join(".crew")).unwrap();
    std::fs::write(d.join(".crew/check"), check).unwrap();
    let stub = oauthstub::serve(move |_, body| match body.contains("`SHAPE: <reply|") {
        true => (200, oauthstub::chat_reply(&format!("SHAPE: {shape}"))),
        false => (200, answer(body)),
    });
    let out = Command::new(env!("CARGO_BIN_EXE_crew"))
        .arg("exec")
        .args(args)
        .current_dir(&d)
        // Nothing of the developer's: no key, no settings, no hooks.
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", &home)
        .env("CREW_PROJECT_DIR", &d)
        .env("CREW_SHELL_ENV", "0")
        .env("CREW_CREDENTIALS_PATH", home.join("credentials.json"))
        .env("DASHSCOPE_API_KEY", "sk-decoy-not-a-real-key")
        .env("CREW_DASHSCOPE_BASE_URL", &stub.base)
        .envs(env.iter().copied())
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    (out.status.code(), text(&out.stdout), text(&out.stderr))
}

/// A task that writes `hi.txt`, with `slow` before the answer after it.
pub fn edits(tag: &str, slow: std::time::Duration, args: &[&str]) -> (Option<i32>, String, String) {
    exec(tag, "false", args, move |body| {
        if body.contains("own check failed after") {
            oauthstub::chat_reply("the repair pass talking")
        } else if body.contains(r#""role":"tool""#) {
            std::thread::sleep(slow);
            oauthstub::chat_reply("wrote hi.txt\n@done")
        } else {
            write_call()
        }
    })
}
