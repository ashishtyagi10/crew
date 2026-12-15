use crate::resumeconf::ResumeConfig;
use crate::resumetrust::fixture::*;
use crate::resumetrust::Reason;

#[test]
fn the_launch_flags_come_back_in_order_and_the_prompt_does_not() {
    let j = judge_with(
        &ResumeConfig::default(),
        &["claude", "--resume", U],
        &launch(&[
            "claude",
            "--dangerously-skip-permissions",
            "--model",
            "opus",
            "-c",
            "fix the tests",
        ]),
    );
    assert_eq!(j.rule.as_deref(), Some("claude"));
    assert_eq!(
        j.run,
        Ok(s(&[
            "claude",
            "--resume",
            U,
            "--dangerously-skip-permissions",
            "--model",
            "opus"
        ]))
    );
}

#[test]
fn a_flag_the_rule_does_not_list_means_not_resumed() {
    assert_eq!(claude_run(&["claude", "--foo"]), Err(Reason::FlagNotListed));
    assert_eq!(
        claude_run(&["claude", "-p", "hi"]),
        Err(Reason::FlagNotListed),
        "print mode"
    );
    // Exact names only: a longer flag is not the kept one.
    let near = ["claude", "--dangerously-skip-permissions-x"];
    assert_eq!(claude_run(&near), Err(Reason::FlagNotListed));
}

#[test]
fn crews_own_agent_panes_resume_without_their_prompt() {
    use crate::todopane::agentpick::Agent;
    for (agent, report) in [
        (Agent::Claude, vec!["claude", "--resume", U]),
        (Agent::Codex, vec!["codex", "resume", U]),
    ] {
        let (bin, args) = agent.invocation("fix the login bug").unwrap();
        let mut argv = vec![bin];
        argv.extend(args.iter().map(String::as_str));
        let mut l = launch(&argv);
        l.name = bin.into();
        l.parent = Some("bash".into());
        assert_eq!(run(&report, &l), Ok(s(&report)), "{bin}");
    }
}

#[test]
fn a_subcommand_in_except_is_not_resumed_but_a_flag_value_is_not_one() {
    assert_eq!(
        claude_run(&["claude", "mcp", "serve"]),
        Err(Reason::WordExcepted)
    );
    let as_value = claude_run(&["claude", "--model", "mcp"]);
    assert_eq!(
        as_value,
        Ok(s(&["claude", "--resume", U, "--model", "mcp"]))
    );
    assert_eq!(
        claude_run(&["claude", "--", "mcp"]),
        Ok(s(&["claude", "--resume", U]))
    );
    assert_eq!(
        claude_run(&["claude", "fix", "mcp"]),
        Ok(s(&["claude", "--resume", U]))
    );
}

#[test]
fn flag_values_follow_the_rule() {
    let inline = claude_run(&["claude", "--model=opus"]);
    assert_eq!(inline, Ok(s(&["claude", "--resume", U, "--model=opus"])));
    assert_eq!(
        claude_run(&["claude", "--verbose=yes"]),
        Err(Reason::FlagValue)
    );
    assert_eq!(claude_run(&["claude", "--model"]), Err(Reason::FlagValue));
    // One value is taken even when it starts with `-`.
    let dash = claude_run(&["claude", "--model", "-x"]);
    assert_eq!(dash, Ok(s(&["claude", "--resume", U, "--model", "-x"])));
    let many = claude_run(&["claude", "--add-dir", "a", "b", "--verbose", "go"]);
    assert_eq!(
        many,
        Ok(s(&[
            "claude",
            "--resume",
            U,
            "--add-dir",
            "a",
            "b",
            "--verbose"
        ]))
    );
    let ctl = claude_run(&["claude", "--model", "op\u{1b}us"]);
    assert_eq!(
        ctl,
        Err(Reason::FlagValue),
        "a control character comes back"
    );
}

#[test]
fn an_earlier_session_pick_is_dropped_with_its_value() {
    let old = "11111111-2222-3333-4444-555555555555";
    let want = Ok(s(&["claude", "--resume", U, "--model", "opus"]));
    assert_eq!(
        claude_run(&["claude", "--resume", old, "--model", "opus"]),
        want
    );
    assert_eq!(
        claude_run(&["claude", "-r", "picker", "--model", "opus"]),
        want
    );
}

#[test]
fn a_rule_without_flags_never_reads_the_command_line() {
    let mut l = launch(&["codex", "--weird", "do it"]);
    l.name = "codex".into();
    assert_eq!(
        run(&["codex", "resume", U], &l),
        Ok(s(&["codex", "resume", U]))
    );
}

/// A rule's own words need not be in its `flags`: a program started the
/// way it resumes reads past them.
#[test]
fn the_rules_own_words_in_the_launch_line_are_skipped() {
    let mut cfg = ResumeConfig::default();
    let toml =
        "command = [\"crush\", \"--session\", \"<uuid>\"]\nflags = { \"--verbose\" = \"keep\" }\n";
    cfg.trust
        .insert("crush".into(), toml::from_str(toml).unwrap());
    let mut l = launch(&["crush", "--session", U, "--verbose"]);
    l.name = "crush".into();
    let report = ["crush", "--session", U];
    let want = Ok(s(&["crush", "--session", U, "--verbose"]));
    assert_eq!(judge_with(&cfg, &report, &l).run, want);
}
