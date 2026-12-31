use super::*;

use std::sync::atomic::Ordering;

fn capture() -> (
    std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    impl FnMut(PluginEvent) -> anyhow::Result<()>,
) {
    let said = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = said.clone();
    let emit = move |ev: PluginEvent| {
        if let PluginEvent::Message { text, .. } = &ev {
            sink.lock().unwrap().push(text.clone());
        }
        Ok(())
    };
    (said, emit)
}

fn failed() -> Outcome {
    outcome(Ok(
        "exit 101\nerror[E0308]: mismatched types\n  --> src/a.rs:4:9\n".into(),
    ))
}

/// The brief for `o`, with nothing known about what came before it.
fn brief<'a>(cmd: &'a str, o: &'a Outcome, seen: Option<&'a str>) -> Failure<'a> {
    Failure {
        task: 1,
        cmd,
        o,
        seen,
        passed_before: false,
        dir: None,
    }
}

#[test]
fn the_pass_is_handed_the_command_the_output_and_one_instruction() {
    let task = repair_task(&brief("cargo test", &failed(), None), None);
    assert!(task.contains("Command: cargo test"), "{task}");
    assert!(task.contains("error[E0308]"), "{task}");
    assert!(task.contains("do not weaken or delete"), "{task}");
    assert!(task.contains("do not commit"), "{task}");
}

#[cfg(unix)]
#[test]
fn a_pass_runs_once_and_never_starts_another_from_inside_itself() {
    let session = Session::default();
    let (said, mut emit) = capture();
    let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = asked.clone();
    // The repair itself asks for another pass — the shape a real one has,
    // since fixing the build changes files, which runs the check again.
    let mut repair = move |t: &str| {
        seen.lock().unwrap().push(t.to_string());
        let inner = Session::default();
        inner.repairing.store(true, Ordering::Relaxed);
        Ok(())
    };
    // `false` as the command, not a real build: the pass re-runs the check
    // itself, and a test that shells out to `cargo test` would run this
    // suite inside itself.
    let o = failed();
    take_one_pass(&session, &brief("false", &o, None), &mut repair, &mut emit).unwrap();
    assert_eq!(asked.lock().unwrap().len(), 1, "more than one pass ran");
    assert!(!session.repairing.load(Ordering::Relaxed), "the flag stuck");
    let text = said.lock().unwrap().join("\n");
    assert!(text.contains("taking one pass"), "{text}");
    assert!(
        text.contains("one pass was not enough"),
        "a still-failing check must say so: {text}"
    );
}

#[test]
fn a_session_already_repairing_takes_no_pass_at_all() {
    let session = Session::default();
    session.repairing.store(true, Ordering::Relaxed);
    let (said, mut emit) = capture();
    let mut repair = |_: &str| panic!("a second pass was started");
    let o = failed();
    take_one_pass(&session, &brief("false", &o, None), &mut repair, &mut emit).unwrap();
    assert!(said.lock().unwrap().is_empty());
}

#[test]
fn a_stopped_task_starts_no_pass() {
    let session = Session::default();
    session.cancel.store(true, Ordering::Relaxed);
    let (said, mut emit) = capture();
    let mut repair = |_: &str| panic!("a pass after a stop");
    let o = failed();
    take_one_pass(&session, &brief("false", &o, None), &mut repair, &mut emit).unwrap();
    assert!(said.lock().unwrap().is_empty());
}

/// The verdict before the pass is out of date once the pass has edited: it was all that was said
/// when the pass itself ended in an error.
#[cfg(unix)]
#[test]
fn a_pass_that_ends_in_an_error_still_says_how_the_check_went() {
    let session = Session::default();
    let (said, mut emit) = capture();
    let mut repair = |_: &str| Err(anyhow::anyhow!("no planner"));
    let o = failed();
    let asked = take_one_pass(&session, &brief("false", &o, None), &mut repair, &mut emit);
    assert!(asked.is_err(), "the error is still the caller's");
    let last = said.lock().unwrap().last().cloned().unwrap();
    assert!(last.contains("one pass was not enough"), "{last}");
}

#[test]
fn a_stop_during_the_pass_starts_no_second_check() {
    let session = Session::default();
    let (said, mut emit) = capture();
    let mut repair = |_: &str| {
        session.cancel.store(true, Ordering::Relaxed);
        Ok(())
    };
    let o = failed();
    take_one_pass(&session, &brief("false", &o, None), &mut repair, &mut emit).unwrap();
    let text = said.lock().unwrap().join("\n");
    assert!(!text.contains("check:"), "{text}");
    assert!(!session.repairing.load(Ordering::Relaxed), "the flag stuck");
}

#[test]
fn the_user_can_say_no_and_then_say_yes_again() {
    assert_eq!(asks("don't fix it yourself"), Some(false));
    assert_eq!(asks("Dont fix it yourself."), Some(false));
    assert_eq!(asks("fix it yourself"), Some(true));
    assert_eq!(
        asks("fix the router yourself"),
        None,
        "a task is not a switch"
    );
    let session = Session::default();
    let (_said, mut emit) = capture();
    gate("don't fix it yourself", &session, &mut emit)
        .unwrap()
        .unwrap();
    assert!(!autofix(&session));
    let mut repair = |_: &str| panic!("a pass ran after the user said not to");
    let o = failed();
    take_one_pass(&session, &brief("false", &o, None), &mut repair, &mut emit).unwrap();
    gate("fix it yourself", &session, &mut emit)
        .unwrap()
        .unwrap();
    assert!(autofix(&session));
}

#[test]
fn what_crew_remembers_rides_in_the_repair_prompt_only_when_there_is_something_to_remember() {
    let seen = "seen before: this check failed the same way 2d ago \u{2014} the 2nd time, \
                last in crates/crew-app/src/nav.rs";
    let o = failed();
    let with = repair_task(&brief("cargo test", &o, Some(seen)), None);
    assert!(with.contains(seen), "the pass was not told: {with}");
    assert!(
        with.contains("Fix the cause"),
        "the instruction was lost: {with}"
    );
    let without = repair_task(&brief("cargo test", &o, None), None);
    assert!(
        !without.contains("remembers"),
        "a first failure invented a history: {without}"
    );
}

/// Killed at its limit it has no verdict: nothing is announced, asked or run, and the next failure
/// still gets its pass.
#[test]
fn a_check_that_did_not_finish_takes_no_pass() {
    let session = Session::default();
    let (said, mut emit) = capture();
    let mut repair = |_: &str| panic!("asked to fix a check nobody saw fail");
    let o = outcome(Err("timed out after 120s; command killed".into()));
    take_one_pass(&session, &brief("false", &o, None), &mut repair, &mut emit).unwrap();
    assert!(said.lock().unwrap().is_empty());
    assert!(!session.repairing.load(Ordering::Relaxed), "the flag stuck");
}
