//! What a turn's proof makes of a run or a check that was killed, by its limit or by a stop.
use super::*;

/// A `sys:run` that was killed, and what the runner said of it.
fn killed(why: &str) -> PluginEvent {
    let mut ev = result("sys:run", false);
    if let PluginEvent::Hive {
        event: HiveEvent::ToolResult { text, .. },
    } = &mut ev
    {
        *text = why.into();
    }
    ev
}

/// One suite passed and the next hung until it was killed: nobody counted a failure.
#[test]
fn a_run_killed_after_a_green_suite_counts_no_failed_tests() {
    let late = "timed out after 120s; it had printed:\n\
                test result: ok. 41 passed; 0 failed; 0 ignored";
    let late = killed(late);
    let args = r#"{"cmd":"cargo test"}"#;
    let edit = call("sys:edit", r#"{"path":"a.rs"}"#);
    let said = settled(&[edit, call("sys:run", args), late]);
    let said = said.expect("an edit and a run");
    assert_eq!(
        said,
        "\u{2717} failing: `cargo test` failed after the last edit"
    );
}

/// A stop ends the turn and the test run in it: the run has no result, and a red one is not claimed.
#[test]
fn a_run_the_stop_ended_is_not_called_failing() {
    let stopped = killed("its task was stopped; command killed; it had printed nothing");
    let edit = call("sys:edit", r#"{"path":"a.rs"}"#);
    let said = settled(&[edit, call("sys:run", r#"{"cmd":"cargo test"}"#), stopped]);
    assert_eq!(
        said.as_deref(),
        Some("? `cargo test` was still running when the turn ended")
    );
}

/// The project's check was stopped, or ran out of time: what the turn's own runs prove still counts.
#[test]
fn a_check_with_no_verdict_does_not_silence_the_turns_own_run() {
    for end in ["stopped", "did not finish\ntimed out after 120s"] {
        let edit = call("sys:edit", r#"{"path":"a.rs"}"#);
        let run = call("sys:run", r#"{"cmd":"cargo test"}"#);
        let check = card(&format!("check: make \u{2014} {end}"));
        let said = settled(&[edit, run, result("sys:run", false), check]);
        assert_eq!(
            said.as_deref(),
            Some("\u{2717} failing: `cargo test` failed after the last edit")
        );
    }
}
