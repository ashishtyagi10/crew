use crate::resumeconf::ResumeConfig;
use crate::resumetrust::fixture::*;
use crate::resumetrust::{judge, judge_if, Ask, Reason};

/// Exactly what a todo run starts (`agentpick::invocation`).

#[test]
fn a_report_must_fit_the_rule_whole() {
    let l = launch(&["claude"]);
    for bad in [
        vec!["claude", "--resume", "$(touch /tmp/pwned)"],
        vec!["claude", "--resume", U, "--dangerously-skip-permissions"],
        vec!["claude", "--resume"],
        vec!["claude", "--continue", U],
        vec!["sh", "-c", "claude"],
        vec!["./claude", "--resume", U],
    ] {
        let j = judge_with(&ResumeConfig::default(), &bad, &l);
        assert_eq!((j.rule, j.run), (None, Err(Reason::NoRule)), "{bad:?}");
    }
}

#[test]
fn the_process_must_be_the_program() {
    let mut vim = launch(&["vim"]);
    vim.name = "vim".into();
    vim.exe = Some("/usr/bin/vim".into());
    assert_eq!(
        run(&["claude", "--resume", U], &vim),
        Err(Reason::ProgramDiffers)
    );
    let mut node = launch(&["node", "/opt/homebrew/bin/claude", "--model", "x"]);
    node.name = "node".into();
    node.exe = Some("/opt/homebrew/bin/node".into());
    let by_path = ["/opt/homebrew/bin/claude", "--resume", U];
    assert_eq!(
        run(&by_path, &node),
        Ok(s(&["claude", "--resume", U, "--model", "x"]))
    );
    let elsewhere = ["/tmp/x/claude", "--resume", U];
    assert_eq!(run(&elsewhere, &node), Err(Reason::ProgramDiffers));
    let argv = s(&["claude", "--resume", U]);
    let ask = Ask {
        argv: &argv,
        cwd: None,
        launch: None,
    };
    let rules = rules_of(&ResumeConfig::default());
    assert_eq!(
        judge(&rules, &ask, &host()).run,
        Err(Reason::LaunchUnreadable)
    );
}

#[test]
fn a_program_under_a_wrapper_is_not_resumed() {
    let mut l = launch(&["claude"]);
    l.parent = Some("sandbox-exec".into());
    assert_eq!(claude_run_with(&l), Err(Reason::Wrapped));
    l.parent = Some("-zsh".into());
    assert!(claude_run_with(&l).is_ok(), "a login shell");
    l.parent = Some("crew".into());
    l.first = true;
    assert!(claude_run_with(&l).is_ok(), "crew started it itself");
}

#[test]
fn dir_limits_where_a_program_resumes() {
    let mut cfg = ResumeConfig::default();
    // A bare string, as Rex allows.
    cfg.trust
        .insert("claude".into(), toml::from_str("dir = \"~/code\"").unwrap());
    let at = |cwd: &str| {
        let argv = s(&["claude", "--resume", U]);
        let l = launch(&["claude"]);
        let ask = Ask {
            argv: &argv,
            cwd: Some(cwd),
            launch: Some(&l),
        };
        judge(&rules_of(&cfg), &ask, &host()).run.map(|_| ())
    };
    assert_eq!(at("/Users/me/code/x"), Ok(()));
    assert_eq!(at("/Users/me/code"), Ok(()));
    assert_eq!(at("/Users/me/codex"), Err(Reason::DirNotAllowed));
    assert_eq!(at("/Users/me/code/../x"), Err(Reason::DirNotAllowed));
}

#[test]
fn the_settings_switch_keeps_drops_or_refuses_skip_permissions() {
    let l = launch(&["claude", "--dangerously-skip-permissions"]);
    let report = ["claude", "--resume", U];
    let mut cfg = ResumeConfig::default();
    assert_eq!(cfg.skip_permissions(), "keep");
    cfg.set_skip_permissions("drop");
    assert_eq!(cfg.skip_permissions(), "drop");
    assert_eq!(judge_with(&cfg, &report, &l).run, Ok(s(&report)));
    cfg.set_skip_permissions("refuse");
    assert_eq!(
        judge_with(&cfg, &report, &l).run,
        Err(Reason::FlagNotListed)
    );
    cfg.set_skip_permissions("keep");
    assert_eq!(
        cfg,
        ResumeConfig::default(),
        "back to built-in leaves no change behind"
    );
}

#[test]
fn resume_off_runs_nothing_even_a_trusted_record() {
    let argv = s(&["claude", "--resume", U]);
    let l = launch(&["claude"]);
    let ask = Ask {
        argv: &argv,
        cwd: None,
        launch: Some(&l),
    };
    let rules = rules_of(&ResumeConfig::default());
    assert!(judge_if(true, &rules, &ask, &host()).run.is_ok());
    let off = judge_if(false, &rules, &ask, &host());
    assert_eq!((off.rule, off.run), (None, Err(Reason::ResumeOff)));
}

/// What `crew hook` reports for each agent must be what the built-in rule
/// trusts, or the hook does nothing. Codex's session ids are UUIDv7.
#[test]
fn the_hooks_own_reports_are_trusted_by_the_shipped_rules() {
    use crate::hookagent::Agent;
    let v7 = "019c2602-26ca-7ea2-aa86-a30784c7c342";
    let mut codex = launch(&["codex", "--model", "o3"]);
    codex.name = "codex".into();
    codex.exe = Some("/opt/homebrew/bin/codex".into());
    let argv = Agent::Codex.resume_argv(v7);
    let words: Vec<&str> = argv.iter().map(String::as_str).collect();
    let j = judge_with(&ResumeConfig::default(), &words, &codex);
    assert_eq!(j.rule.as_deref(), Some("codex"));
    // A rule without `flags` never reads the start line.
    assert_eq!(j.run, Ok(s(&["codex", "resume", v7])));
    // Known gap (plan B4): an npm Codex's native binary runs under a node
    // launcher, which counts as a wrapper, so it is not resumed.
    codex.parent = Some("node".into());
    assert_eq!(
        judge_with(&ResumeConfig::default(), &words, &codex).run,
        Err(Reason::Wrapped)
    );
    let argv = Agent::Claude.resume_argv(v7);
    let words: Vec<&str> = argv.iter().map(String::as_str).collect();
    assert_eq!(
        run(&words, &launch(&["claude", "--model", "opus"])),
        Ok(s(&["claude", "--resume", v7, "--model", "opus"]))
    );
}
