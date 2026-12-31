//! What smith says when the task ends, as `crew exec` hears it.
use super::tests::{msg, task};
use super::*;

#[test]
fn a_failed_or_stopped_task_fails_the_run_even_with_an_answer() {
    for end in [
        "\u{2717} task #1: provider timed out",
        "\u{2717} task #1 stopped \u{2014} no file changed",
        "task #1 failed \u{b7} edited 2 files (+3 \u{2212}1): a.rs, b.rs",
        "task #12 stopped \u{b7} edited 1 file: a.rs",
    ] {
        let mut run = Run::new(false);
        run.absorb(task(1, true));
        run.absorb(msg("leaf-0", "half an answer", "task:1"));
        // No tag, as the broker sends these (`exec_e2e` holds it to that).
        run.absorb(msg("agent smith", end, ""));
        run.absorb(task(1, false));
        assert_eq!(run.exit_code(), EXIT_FAILED, "{end}");
    }
    let mut run = Run::new(false);
    run.absorb(task(1, true));
    run.absorb(msg("agent smith", "task #1: edited 1 file: a.rs", ""));
    run.absorb(msg("merge", "done", "task:1"));
    assert_eq!(run.exit_code(), EXIT_OK, "a clean receipt is not a failure");
}

/// Smith's bare notes count while the task runs, whoever else speaks untagged does not: the
/// repair pass's reply comes that way, after the answer.
#[test]
fn how_the_task_ended_is_logged_and_the_repair_pass_is_not_the_answer() {
    let mut run = Run::new(false);
    let early = run.absorb(msg("agent smith", "\u{2717} from no task", ""));
    assert!(early.log.is_empty(), "before the start: {early:?}");
    run.absorb(task(1, true));
    run.absorb(msg("smith \u{2192} user", "wrote a.rs", "task:1"));
    let receipt = "task #1: 1 file changed (+1 \u{2212}0): + a.rs\n```diff\n+a\n```";
    let r = run.absorb(msg("agent smith", receipt, ""));
    assert_eq!(
        r.log,
        ["task #1: 1 file changed (+1 \u{2212}0): + a.rs"],
        "the files, without the patch"
    );
    let r = run.absorb(msg("agent smith", "check: make \u{2014} FAILED\nboom", ""));
    assert_eq!(r.log, ["check: make \u{2014} FAILED\nboom"]);
    let r = run.absorb(msg("fixer \u{2192} user", "\u{2717} could not", ""));
    assert!(r.log.is_empty(), "not smith's: {r:?}");
    run.absorb(task(1, false));
    assert_eq!(run.answer.as_deref(), Some("wrote a.rs"));
    assert_eq!(
        run.exit_code(),
        EXIT_CHECK,
        "the check failed, not the task"
    );
}

/// A run that answered, then heard `notes` from smith.
fn after(notes: &[&str]) -> Run {
    let mut run = Run::new(false);
    run.absorb(task(1, true));
    run.absorb(msg("smith \u{2192} user", "wrote a.rs", "task:1"));
    for n in notes {
        run.absorb(msg("agent smith", n, ""));
    }
    run
}

#[test]
fn the_last_verdict_of_the_check_decides_the_exit_code() {
    let failed = "check: make \u{2014} FAILED\nboom";
    let green = "check: make \u{2014} passed after one pass";
    let hung = "check: make \u{2014} did not finish\ntimed out after 120s";
    let pass = "taking one pass at it";
    for (notes, code) in [
        (&["check: make \u{2014} passed"][..], EXIT_OK),
        (&[failed, pass, green], EXIT_OK),
        (&[failed, pass, failed], EXIT_CHECK),
        (&[hung], EXIT_OK),
        (&[hung, pass, failed], EXIT_CHECK),
        // Nothing says the failure is gone.
        (&[failed, pass, hung], EXIT_CHECK),
    ] {
        assert_eq!(after(notes).exit_code(), code, "{notes:?}");
    }
}

#[test]
fn a_failed_task_and_a_refusal_outrank_a_failing_check() {
    let failed = "check: make \u{2014} FAILED\nboom";
    let mut run = after(&["task #1 failed \u{b7} 1 file changed: a.rs", failed]);
    assert_eq!(run.exit_code(), EXIT_FAILED);
    run.refused = true;
    assert_eq!(run.exit_code(), EXIT_REFUSED);
}

fn answer(text: &str, whole: bool, meta: &str) -> PluginEvent {
    PluginEvent::Answer {
        text: text.into(),
        whole,
        meta: meta.into(),
    }
}

/// A swarm nobody merged and a fan: the last card is one agent's, the broker says what is whole.
#[test]
fn the_brokers_own_answer_stands_in_for_the_last_card() {
    let both = "## api\n3 calls\n\n## docs\n2 calls";
    let mut run = Run::new(false);
    run.absorb(task(1, true));
    // A round before it that ended on an error is over.
    run.absorb(msg("smith \u{2192} user", "[error] 429", "task:1"));
    let r = run.absorb(answer(both, true, "task:1"));
    assert!(r.log.is_empty(), "stdout has it: {r:?}");
    assert_eq!((run.answer.as_deref(), run.exit_code()), (Some(both), 0));
    // The repair pass runs a swarm of its own, untagged: not our answer.
    run.absorb(answer("", false, ""));
    assert_eq!((run.answer.as_deref(), run.exit_code()), (Some(both), 0));
}

#[test]
fn an_answer_with_a_part_missing_is_none_and_stderr_has_what_finished() {
    let mut run = Run::new(false);
    run.absorb(task(1, true));
    run.absorb(msg("api-reader", "\u{2717} failed: 400", "task:1"));
    run.absorb(msg("docs-reader", "2 calls\nand why", "task:1"));
    assert_eq!(run.exit_code(), EXIT_OK, "the last card alone reads well");
    let r = run.absorb(answer("2 calls\nand why", false, "task:1"));
    assert_eq!(r.log, vec!["not the whole answer:\n2 calls\nand why"]);
    assert_eq!((&run.answer, run.exit_code()), (&None, EXIT_FAILED));
    // A later round that answered is a run that worked.
    run.absorb(msg("smith \u{2192} user", "all of it", "task:1"));
    assert_eq!(run.exit_code(), EXIT_OK);
}

/// Why a sub-agent's reply was cut is its last line.
#[test]
fn a_cut_sub_agents_card_is_logged_with_its_reason() {
    let cut = "Reading it:\n\nstopped \u{2014} the model's next reply failed: 429";
    let r = Run::new(false).absorb(msg("coder", cut, "task:1 \u{b7} sub \u{b7} 2s"));
    assert!(r.log[0].ends_with("reply failed: 429"), "{r:?}");
}

/// A command, a note: no task ever starts, so the broker's word that the send is over ends the run.
#[test]
fn a_send_that_starts_no_task_ends_the_run() {
    let over = |seq, ok, text: &str| PluginEvent::Answered {
        seq,
        ok,
        text: text.into(),
    };
    let mut run = Run::new(false);
    run.absorb(msg("agent smith", "the banner", ""));
    run.absorb(msg("agent smith", "the help", ""));
    run.absorb(over(2, true, "another send's"));
    assert!(!run.done, "exec's one send is number 1");
    run.absorb(over(1, true, "the help"));
    assert!(run.done);
    assert_eq!(run.answer.as_deref(), Some("the help"), "not the banner");
    assert_eq!(run.exit_code(), EXIT_OK);

    let mut run = Run::new(false);
    let r = run.absorb(over(1, false, "unknown construct /x"));
    assert!(run.done && run.answer.is_none());
    assert_eq!(r.log, ["unknown construct /x"], "stderr says why");
    assert_eq!(run.exit_code(), EXIT_FAILED);
}
