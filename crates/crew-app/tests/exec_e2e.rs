//! `crew exec` end to end: the real binary spawns itself as the broker, over the mock provider
//! (`CREW_BROKER_MOCK_REPLY`, keyless), and the answer lands on stdout alone.
use std::process::Command;

#[cfg(unix)]
#[path = "../../crew-plugin/tests/common/oauthstub.rs"]
mod oauthstub;

fn crew(dir: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_crew"))
        .args(args)
        .current_dir(dir)
        .env("CREW_BROKER_MOCK_REPLY", "hello from the mock")
        .env("CREW_PROJECT_DIR", dir)
        // Hermetic, as `crew-plugin/tests/common`: no login-shell probe, no real ~/.crew.
        .env("CREW_SHELL_ENV", "0")
        .env("HOME", dir)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap()
}

fn scratch(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("crew-exec-e2e-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn exec_prints_the_answer_to_stdout_and_exits_0() {
    let d = scratch("ok");
    let out = crew(&d, &["exec", "say hi"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "hello from the mock"
    );
}

#[test]
fn exec_with_no_prompt_is_a_usage_error() {
    let d = scratch("usage");
    let out = crew(&d, &["exec"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
}

/// The stub's answer that asks for `hi.txt` to be written.
#[cfg(unix)]
fn write_call() -> String {
    serde_json::json!({
        "choices": [{"finish_reason": "tool_calls", "message": {
            "role": "assistant", "content": "writing it",
            "tool_calls": [{"id": "c1", "type": "function", "function": {
                "name": "sys__write_file", "arguments": r#"{"path":"hi.txt","content":"hi\n"}"#}}],
        }}],
        "usage": {"prompt_tokens": 10, "completion_tokens": 10}
    })
    .to_string()
}

/// A git project whose own check fails, against a stub provider that says "reply" to the router and
/// `answer(body)` to every other call. `(exit code, stdout, stderr)`.
#[cfg(unix)]
fn exec(
    tag: &str,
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
    std::fs::write(d.join(".crew/check"), "false\n").unwrap();
    let stub = oauthstub::serve(move |_, body| match body.contains("`SHAPE: <reply|") {
        true => (200, oauthstub::chat_reply("SHAPE: reply")),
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
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    (out.status.code(), text(&out.stdout), text(&out.stderr))
}

/// A task that writes `hi.txt`, with `slow` before the answer after it.
#[cfg(unix)]
fn edits(tag: &str, slow: std::time::Duration, args: &[&str]) -> (Option<i32>, String, String) {
    exec(tag, args, move |body| {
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

/// Every model of the chain spends its whole reply thinking, at once or after an edit: no answer on
/// stdout, exit 1. It was a clean run whose answer read "(cut off at the token limit)".
#[cfg(unix)]
#[test]
fn a_run_whose_every_model_was_cut_before_a_word_has_no_answer() {
    let cut = || {
        serde_json::json!({
            "choices": [{"finish_reason": "length", "message": {"role": "assistant", "content": ""}}],
            "usage": {"prompt_tokens": 10, "completion_tokens": 4096}
        })
        .to_string()
    };
    let why = "cut off at the token limit before a word";
    let (code, out, err) = exec("cut", &["say hi"], move |_| cut());
    assert_eq!((code, out.as_str()), (Some(1), ""), "{err}");
    assert!(err.contains(&format!("[error] {why}")), "{err}");
    let (code, out, err) = exec("cut-edit", &["add a greeting"], move |body| {
        match body.contains(r#""role":"tool""#) {
            true => cut(),
            false => write_call(),
        }
    });
    assert_eq!((code, out.as_str()), (Some(1), ""), "{err}");
    // What it wrote above the edit, and why there is no more; the receipt says it failed too.
    let kept = format!("writing it\n\nstopped \u{2014} the model's next reply failed: {why}");
    assert!(err.contains(&kept), "{err}");
    let head = "task #1 failed \u{b7} 1 file changed";
    assert!(err.contains(head), "{err}");
}

#[cfg(unix)]
#[test]
fn stderr_says_which_files_changed_and_that_the_check_failed() {
    let (code, out, err) = edits("receipt", std::time::Duration::ZERO, &["add a greeting"]);
    assert_eq!(out.trim(), "wrote hi.txt", "stdout is the answer alone");
    assert_eq!(code, Some(0), "{err}");
    let head = err.lines().find(|l| l.starts_with("task #1: "));
    let head = head.unwrap_or_else(|| panic!("no receipt: {err}"));
    assert!(head.contains("1 file changed (+1 "), "{err}");
    assert!(head.ends_with("+ hi.txt"), "no hint, no patch: {err}");
    assert!(!err.contains("```") && !err.contains("undo that"), "{err}");
    assert!(err.contains("check: false \u{2014} FAILED"), "{err}");
    assert!(err.contains("one pass was not enough"), "{err}");
}

#[cfg(unix)]
#[test]
fn a_timed_out_run_says_what_it_left_changed() {
    let slow = std::time::Duration::from_secs(30);
    // Room for a loaded machine to reach the edit; the answer after it never comes in time.
    let args = ["--timeout", "8", "add a greeting"];
    let (code, out, err) = edits("timeout", slow, &args);
    assert_eq!((code, out.as_str()), (Some(1), ""), "{err}");
    assert!(
        err.contains("task #1 stopped \u{b7} 1 file changed"),
        "{err}"
    );
    assert!(!err.contains("check:"), "a stop starts nothing: {err}");
    assert!(err.trim_end().ends_with("timed out (--timeout)"), "{err}");
}
