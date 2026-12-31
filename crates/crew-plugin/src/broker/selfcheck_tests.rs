use super::super::checkverdict::FAIL_LINES;
use super::*;

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "crew-selfcheck-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(dir.join(".crew")).unwrap();
    dir
}

#[test]
fn the_command_is_the_first_real_line_of_the_declared_file() {
    let dir = temp("declared");
    std::fs::write(
        dir.join(".crew").join("check"),
        "# the project's gate\n\ncargo test --workspace\nnever reached\n",
    )
    .unwrap();
    assert_eq!(command_at(&dir).as_deref(), Some("cargo test --workspace"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_project_with_no_declared_check_has_none() {
    let dir = temp("none");
    assert_eq!(command_at(&dir), None);
    std::fs::write(dir.join(".crew").join("check"), "# only a comment\n").unwrap();
    assert_eq!(command_at(&dir), None, "a comment is not a command");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn what_a_project_probably_checks_with_is_read_off_its_marker_file() {
    let dir = temp("detect");
    assert_eq!(detected_at(&dir), None);
    std::fs::write(dir.join("Cargo.toml"), "[package]\n").unwrap();
    assert_eq!(detected_at(&dir), Some("cargo check --workspace"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_command_that_ran_and_failed_is_a_failure_even_though_the_shell_worked() {
    // `sys:run` answers Ok("exit 3\n…") for a command that ran and failed;
    // reading the Result alone would call that a pass.
    let o = outcome(Ok("exit 3\nerror[E0308]: mismatched types\n".into()));
    assert!(!o.ok, "a non-zero exit read as a pass");
    let said = line("cargo check", &o);
    assert!(said.contains("FAILED"), "{said}");
    assert!(said.contains("error[E0308]"), "{said}");
    assert!(!said.contains("exit 3"), "the exit line is noise: {said}");
}

#[test]
fn a_clean_run_is_one_line_and_a_shell_that_could_not_start_gives_no_verdict() {
    assert_eq!(
        line("cargo check", &outcome(Ok("exit 0\nFinished\n".into()))),
        "check: cargo check — passed"
    );
    let o = outcome(Err("spawn /bin/sh: no such file".into()));
    assert!(!o.ok && line("x", &o).contains("did not finish\nspawn /bin/sh"));
}

#[test]
fn only_the_head_of_a_long_failure_is_shown() {
    let long: String = (0..50).map(|i| format!("error {i}\n")).collect();
    let said = line("make", &outcome(Ok(format!("exit 1\n{long}"))));
    assert_eq!(said.lines().count(), 1 + FAIL_LINES);
}

#[test]
fn nothing_is_said_when_a_task_changed_nothing() {
    let session = Session::default();
    let mut said = Vec::new();
    let mut emit = |ev: PluginEvent| {
        if let PluginEvent::Message { text, .. } = &ev {
            said.push(text.clone());
        }
        Ok(())
    };
    let mut repair = |_: &str| panic!("a check that never ran cannot fail");
    after_task(&session, 1, false, &mut repair, &mut emit).unwrap();
    assert!(said.is_empty());
}

#[test]
fn the_tip_is_said_once_and_only_when_it_can_name_the_command() {
    assert!(note("cargo check --workspace").contains(".crew/check"));
    assert!(note("cargo check --workspace").contains("cargo check --workspace"));
}

#[test]
fn the_repeat_is_one_extra_line_under_the_failure_and_nothing_when_it_is_new() {
    let o = outcome(Ok("exit 1\nerror[E0308]: mismatched types\n".into()));
    let alone = said("cargo check", &o, None);
    assert_eq!(alone, line("cargo check", &o), "a new failure said more");
    let repeat = said("cargo check", &o, Some("seen before: twice now"));
    assert_eq!(
        repeat.lines().count(),
        alone.lines().count() + 1,
        "the repeat cost more than its one line: {repeat}"
    );
    assert!(repeat.ends_with("seen before: twice now"), "{repeat}");
}

#[test]
fn a_pass_is_never_told_it_has_been_seen_before() {
    let o = outcome(Ok("exit 0\n".into()));
    assert_eq!(said("cargo check", &o, None), "check: cargo check — passed");
}

#[test]
fn a_command_from_the_repo_is_named_with_its_source_and_one_typed_here_is_not() {
    // The verdict is the only place a user sees what ran. A command nobody
    // on this machine wrote must say where it came from.
    assert_eq!(
        named("cargo test", Some("AGENTS.md")),
        "cargo test (from AGENTS.md)"
    );
    assert_eq!(named("cargo test", None), "cargo test");
    let o = Outcome {
        ok: true,
        ran: true,
        text: "exit 0\n".into(),
    };
    assert_eq!(
        line(&named("cargo test", Some("CLAUDE.md")), &o),
        "check: cargo test (from CLAUDE.md) \u{2014} passed"
    );
}

#[test]
fn the_graph_keeps_a_verdict_and_nothing_of_a_check_that_did_not_finish() {
    let kept = |r| remembered(&outcome(r));
    assert_eq!(kept(Ok("exit 0\n".into())).as_deref(), Some("passed"));
    let failed = kept(Ok("exit 1\nerror: no\n".into())).unwrap();
    assert!(failed.starts_with("failed: "), "{failed}");
    assert_eq!(kept(Err("timed out after 120s".into())), None);
}
