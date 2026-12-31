//! `crew exec` end to end: the real binary spawns itself as the broker, over the mock provider
//! (`CREW_BROKER_MOCK_REPLY`, keyless), and the answer lands on stdout alone.
use std::process::Command;

#[path = "common/execinline.rs"]
mod execinline;
#[cfg(unix)]
#[path = "common/execlate.rs"]
mod execlate;
#[cfg(unix)]
#[path = "common/execstub.rs"]
mod execstub;
#[cfg(unix)]
#[path = "../../crew-plugin/tests/common/oauthstub.rs"]
mod oauthstub;
#[cfg(unix)]
use execstub::{edits, exec, exec_as, write_call, writes};

fn crew(dir: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_crew"))
        .args(args)
        .current_dir(dir)
        .env("CREW_BROKER_MOCK_REPLY", "hello from the mock")
        .env("CREW_PROJECT_DIR", dir)
        // The scratch folder is no repository, also when the temp dir is inside one.
        .env("GIT_CEILING_DIRECTORIES", dir.parent().unwrap())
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
    let (code, out, err) = exec("cut", "false", &["say hi"], move |_| cut());
    assert_eq!((code, out.as_str()), (Some(1), ""), "{err}");
    assert!(err.contains(&format!("[error] {why}")), "{err}");
    let (code, out, err) = exec(
        "cut-edit",
        "false",
        &["add a greeting"],
        move |body| match body.contains(r#""role":"tool""#) {
            true => cut(),
            false => write_call(),
        },
    );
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
    assert_eq!(code, Some(4), "the project is red: {err}");
    let head = err.lines().find(|l| l.starts_with("task #1: "));
    let head = head.unwrap_or_else(|| panic!("no receipt: {err}"));
    assert!(head.contains("1 file changed (+1 "), "{err}");
    assert!(head.ends_with("+ hi.txt"), "no hint, no patch: {err}");
    assert!(!err.contains("```") && !err.contains("undo that"), "{err}");
    assert!(err.contains("check: false \u{2014} FAILED"), "{err}");
    assert!(err.contains("one pass was not enough"), "{err}");
}

/// The check fails after the edit and passes after the repair pass: the last verdict decides.
#[cfg(unix)]
#[test]
fn a_check_the_repair_pass_turned_green_exits_0() {
    let check = "test -f fixed.txt";
    let (code, out, err) = exec("repaired", check, &["add a greeting"], |body| {
        let repair = body.contains("own check failed after");
        match (body.contains(r#""role":"tool""#), repair) {
            (false, false) => write_call(),
            (false, true) => writes("fixed.txt"),
            (true, false) => oauthstub::chat_reply("wrote hi.txt\n@done"),
            (true, true) => oauthstub::chat_reply("the repair pass talking"),
        }
    });
    let failed = format!("check: {check} \u{2014} FAILED");
    assert!(err.contains(&failed), "red after the edit: {err}");
    let green = format!("check: {check} \u{2014} passed after one pass");
    assert!(err.contains(&green), "{err}");
    // What the pass wrote is told between the two, as its own and with no patch.
    let made = "\ntask #1 repair pass \u{b7} 1 file changed (+1 \u{2212}0): + fixed.txt\n";
    let (at, end) = (err.find(made), err.find(&green));
    assert!(at.is_some() && at < end, "{err}");
    assert_eq!((code, out.trim()), (Some(0), "wrote hi.txt"), "{err}");
}

/// The model dies after the pass's edit: half a repair is not headed like a whole one.
#[cfg(unix)]
#[test]
fn a_repair_pass_whose_model_died_says_so() {
    let (code, _, err) = exec("half", "test -f fixed.txt", &["add a greeting"], |body| {
        let repair = body.contains("own check failed after");
        match (body.contains(r#""role":"tool""#), repair) {
            (false, false) => write_call(),
            (false, true) => writes("fixed.txt"),
            (true, false) => oauthstub::chat_reply("wrote hi.txt\n@done"),
            (true, true) => "{}".into(),
        }
    });
    let head = "task #1 repair pass failed \u{b7} 1 file changed (+1 \u{2212}0): + fixed.txt\n";
    assert!(err.contains(head), "no hint in a log: {err}");
    assert_eq!(code, Some(0), "the project is green: {err}");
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

/// Two workers, and a closing call cut before a word: stdout held the last worker's part alone.
/// And a fan, whose every card is a sub-agent's: it had no answer at all, exit 1.
#[cfg(unix)]
#[test]
fn an_answer_no_one_card_holds_is_printed_whole() {
    let (code, out, err) = exec_as("swarm", "parts", "true", &["compare"], |body| {
        let part = |p: &str| body.contains(p);
        match (part("PART-A"), part("PART-B")) {
            _ if part("You lead a crew of workers") => serde_json::json!({
                "choices": [{"finish_reason": "length", "message": {"role": "assistant", "content": ""}}]
            })
            .to_string(),
            (true, false) => oauthstub::chat_reply("3 calls\nin the api"),
            (false, true) => oauthstub::chat_reply("2 calls\nin the docs"),
            _ => oauthstub::chat_reply(
                r#"[{"id":0,"title":"Read the API","prompt":"PART-A","deps":[],"specialty":"api"},
                    {"id":1,"title":"Read the docs","prompt":"PART-B","deps":[],"specialty":"docs"}]"#,
            ),
        }
    });
    let both = "## Read the API\n3 calls\nin the api\n\n## Read the docs\n2 calls\nin the docs";
    assert_eq!((code, out.trim()), (Some(0), both), "{err}");
    assert!(err.contains("could not combine"), "{err}");
    let (code, out, err) = exec_as("fan", "fan", "true", &["everyone, name it"], |_| {
        oauthstub::chat_reply("call it crew")
    });
    assert_eq!((code, out.trim()), (Some(0), "call it crew"), "{err}");
}
