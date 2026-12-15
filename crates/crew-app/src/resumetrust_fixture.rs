//! Shared by the trust and flag tests: a claude started from a zsh
//! prompt, and the built-in rules on a made-up home.
use super::*;
use crate::resumeconf::ResumeConfig;

pub(crate) const U: &str = "015d3962-6f9e-45c3-92bc-c7cef5068215";

pub(crate) fn host() -> Host {
    Host {
        home: Some("/Users/me".into()),
        windows: false,
    }
}

pub(crate) fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

/// The rules in force for `cfg`, none of them left out.
pub(crate) fn rules_of(cfg: &ResumeConfig) -> Vec<Rule> {
    let (rules, warn) = crate::resumecompile::compile_all(cfg, &host());
    assert!(warn.is_empty(), "{warn:?}");
    rules
}

/// A claude started from a zsh prompt as `argv`.
pub(crate) fn launch(argv: &[&str]) -> OwnerLaunch {
    OwnerLaunch {
        argv: s(argv),
        name: "claude".into(),
        exe: Some("/Users/me/.local/bin/claude".into()),
        cwd: Some("/w".into()),
        parent: Some("zsh".into()),
        first: false,
    }
}

pub(crate) fn judge_with(cfg: &ResumeConfig, report: &[&str], l: &OwnerLaunch) -> Judged {
    let argv = s(report);
    let ask = Ask {
        argv: &argv,
        cwd: None,
        launch: Some(l),
    };
    judge(&rules_of(cfg), &ask, &host())
}

pub(crate) fn run(report: &[&str], l: &OwnerLaunch) -> Result<Vec<String>, Reason> {
    judge_with(&ResumeConfig::default(), report, l).run
}

pub(crate) fn claude_run(launch_argv: &[&str]) -> Result<Vec<String>, Reason> {
    run(&["claude", "--resume", U], &launch(launch_argv))
}

pub(crate) fn claude_run_with(l: &OwnerLaunch) -> Result<Vec<String>, Reason> {
    run(&["claude", "--resume", U], l)
}
