//! `crew exec` given something the broker answers with no task. Each of these waited for good.
use super::{crew, scratch};

/// `(exit code, stdout, stderr)` of `crew exec` in `d`; the time limit ends a run that hangs.
fn run(d: &std::path::Path, args: &[&str]) -> (Option<i32>, String, String) {
    let out = crew(d, &[&["exec", "--timeout", "20"], args].concat());
    let text = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
    (out.status.code(), text(&out.stdout), text(&out.stderr))
}

#[test]
fn a_command_is_answered_on_stdout_and_ends() {
    let d = scratch("inline");
    let (code, out, err) = run(&d, &["/help"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(out.contains("/model"), "{out}");
    // The banner is said in the same voice, before it.
    assert!(!out.contains("S M I T H"), "the answer alone: {out}");
    // A second run in the folder has a conversation to offer: not the answer either.
    run(&d, &["say hi"]);
    let (code, out, _) = run(&d, &["/stop"]);
    assert_eq!((code, out.as_str()), (Some(0), "nothing is running"));
}

#[test]
fn a_command_that_did_nothing_fails_with_stdout_empty() {
    let d = scratch("inline-unknown");
    for (line, why) in [
        ("/goal ship it", "retired"),
        ("/zzzz", "unknown construct"),
        // The scratch folder is no git repository.
        ("/diff", "diff failed"),
    ] {
        let (code, out, err) = run(&d, &[line]);
        assert_eq!((code, out.as_str()), (Some(1), ""), "{line}: {err}");
        assert!(err.contains(why), "{line}: {err}");
    }
}

/// One line is a note; a markdown document is a task, and nothing is kept of it.
#[test]
fn a_note_is_kept_and_a_markdown_prompt_is_run() {
    let d = scratch("inline-note");
    let kept = d.join(".crew/memory.md");
    let (code, out, err) = run(&d, &["# Task\n\nsay hi"]);
    assert_eq!(
        (code, out.as_str()),
        (Some(0), "hello from the mock"),
        "{err}"
    );
    assert!(!kept.exists());
    let (code, out, err) = run(&d, &["#use pnpm"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(out.starts_with("remembered (1 note)"), "{out}");
    assert_eq!(std::fs::read_to_string(kept).unwrap(), "- use pnpm\n");
}

/// The pane's `!cmd` asks nobody. A prompt can come from a file, so here it takes `--yes`.
#[test]
fn a_shell_line_is_refused_without_yes() {
    let d = scratch("inline-shell");
    let (code, out, err) = run(&d, &["!echo hi > ran.txt"]);
    assert_eq!((code, out.as_str()), (Some(3), ""), "{err}");
    assert!(
        err.contains("pass --yes") && !d.join("ran.txt").exists(),
        "{err}"
    );
}

#[cfg(unix)]
#[test]
fn a_shell_line_runs_with_yes_and_its_failure_is_the_runs() {
    let d = scratch("inline-shell-yes");
    let (code, out, err) = run(&d, &["--yes", "!echo hi"]);
    assert_eq!((code, out.as_str()), (Some(0), "exit 0\nhi"), "{err}");
    let (code, out, err) = run(&d, &["--yes", "!echo no; exit 3"]);
    assert_eq!((code, out.as_str()), (Some(1), ""), "{err}");
    assert!(err.contains("exit 3\nno"), "{err}");
}
