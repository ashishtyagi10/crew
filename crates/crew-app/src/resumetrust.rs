//! Whether a resume record may run, and what runs (resume plan A5).
//!
//! A program's report is a request. The command that runs is rebuilt from
//! the rule: the program the rule names, the words of the report the rule
//! matched, then the flags the program was started with that the rule
//! keeps, read from the OS, never from the report.
use crew_term::OwnerLaunch;

use crate::resumepath::Host;
use crate::resumerule::Rule;
use crate::resumewords::fits;

/// Why a record does not run; Rex's names, so its docs explain them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reason {
    /// `[resume] enabled = false`.
    ResumeOff,
    /// No rule names the command, or the report goes past the rule.
    NoRule,
    /// The process is not the program the command starts.
    ProgramDiffers,
    /// It runs under a program other than a shell or itself.
    Wrapped,
    /// The folder is outside the rule's `dir`.
    DirNotAllowed,
    /// Started with a flag the rule does not list, or refuses.
    FlagNotListed,
    /// A flag's values do not fit the rule.
    FlagValue,
    /// Started with a subcommand in the rule's `except`.
    WordExcepted,
    /// The OS would not say how the program was started.
    LaunchUnreadable,
}

impl Reason {
    pub(crate) fn word(self) -> &'static str {
        match self {
            Reason::ResumeOff => "resume_off",
            Reason::NoRule => "no_rule",
            Reason::ProgramDiffers => "program_differs",
            Reason::Wrapped => "wrapped",
            Reason::DirNotAllowed => "dir_not_allowed",
            Reason::FlagNotListed => "flag_not_listed",
            Reason::FlagValue => "flag_value",
            Reason::WordExcepted => "word_excepted",
            Reason::LaunchUnreadable => "launch_unreadable",
        }
    }
}

/// One record, as the rules see it.
pub(crate) struct Ask<'a> {
    pub argv: &'a [String],
    /// The folder the report named.
    pub cwd: Option<&'a str>,
    /// How the owner was started, if the OS said.
    pub launch: Option<&'a OwnerLaunch>,
}

/// The rule that named the command, and what would run or why not.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Judged {
    pub rule: Option<String>,
    pub run: Result<Vec<String>, Reason>,
}

/// Shells a program may run under; anything else is a wrapper.
const SHELLS: &[&str] = &[
    "sh",
    "bash",
    "zsh",
    "fish",
    "dash",
    "ksh",
    "mksh",
    "tcsh",
    "csh",
    "nu",
    "elvish",
    "xonsh",
    "pwsh",
    "powershell",
    "cmd",
    "login",
];
/// Runtimes that start a program from its script (`node …/claude`).
const RUNTIMES: &[&str] = &["node", "bun", "deno"];

/// [`judge`], unless resume is off, when nothing runs.
pub(crate) fn judge_if(enabled: bool, rules: &[Rule], ask: &Ask, host: &Host) -> Judged {
    if !enabled {
        return Judged {
            rule: None,
            run: Err(Reason::ResumeOff),
        };
    }
    judge(rules, ask, host)
}

pub(crate) fn judge(rules: &[Rule], ask: &Ask, host: &Host) -> Judged {
    let Some((rule, prog)) = named(rules, ask.argv, host) else {
        return Judged {
            rule: None,
            run: Err(Reason::NoRule),
        };
    };
    let run = rebuild(rule, &prog, ask, host);
    Judged {
        rule: Some(rule.name.clone()),
        run,
    }
}

/// The first rule whose command the whole report fits, and the program
/// word it matched.
fn named<'r>(rules: &'r [Rule], argv: &[String], host: &Host) -> Option<(&'r Rule, String)> {
    let (first, rest) = argv.split_first()?;
    rules.iter().find_map(|r| {
        let prog = r.program.iter().find(|p| {
            *p == first
                || (host.bare(p) && host.absolute(first) && host.base(first) == host.base(p))
        })?;
        let fit =
            rest.len() == r.args.len() && r.args.iter().zip(rest).all(|(m, w)| fits(m, w, host));
        fit.then(|| (r, prog.clone()))
    })
}

fn rebuild(rule: &Rule, prog: &str, ask: &Ask, host: &Host) -> Result<Vec<String>, Reason> {
    let launch = ask.launch.ok_or(Reason::LaunchUnreadable)?;
    let skip =
        started_as(launch, prog, ask.argv[0].as_str(), host).ok_or(Reason::ProgramDiffers)?;
    let parent = launch
        .parent
        .as_deref()
        .map(|p| host.base(p.trim_start_matches('-')));
    let own = parent
        .as_deref()
        .is_some_and(|p| p == host.base(&launch.name));
    if !launch.first && !own && !parent.is_some_and(|p| SHELLS.contains(&p.as_str())) {
        return Err(Reason::Wrapped);
    }
    let cwd = ask.cwd.or(launch.cwd.as_deref());
    if !rule.dir.is_empty()
        && !cwd.is_some_and(|c| rule.dir.iter().any(|d| host.inside(c, d, false)))
    {
        return Err(Reason::DirNotAllowed);
    }
    let mut run: Vec<String> = std::iter::once(prog.to_string())
        .chain(ask.argv[1..].iter().cloned())
        .collect();
    if let Some(flags) = &rule.flags {
        let mut args = &launch.argv[skip..];
        let own_words = args.len() >= rule.args.len()
            && rule.args.iter().zip(args).all(|(m, w)| fits(m, w, host));
        if own_words {
            args = &args[rule.args.len()..];
        }
        run.extend(crate::resumeflags::kept(args, flags, &rule.except)?);
    }
    Ok(run)
}

/// Where the program's own arguments start in the owner's command line
/// when the owner is `prog`: `claude …`, `/opt/homebrew/bin/claude …` or
/// `node /opt/homebrew/bin/claude …`. A reported absolute path must be
/// the very file that runs.
fn started_as(l: &OwnerLaunch, prog: &str, reported: &str, host: &Host) -> Option<usize> {
    let want = host.base(prog);
    let zero = l.argv.first()?;
    let is = |w: &str| host.base(w) == want;
    let skip = if is(zero) || is(&l.name) {
        1
    } else if [zero.as_str(), l.name.as_str()]
        .iter()
        .any(|w| RUNTIMES.contains(&host.base(w).as_str()))
        && l.argv
            .get(1)
            .is_some_and(|s| is(s) || host.base(s).strip_suffix(".js") == Some(want.as_str()))
    {
        2
    } else {
        return None;
    };
    let path = &l.argv[skip - 1];
    if host.absolute(reported) && path != reported && l.exe.as_deref() != Some(reported) {
        return None;
    }
    Some(skip)
}

#[cfg(test)]
#[path = "resumetrust_fixture.rs"]
pub(crate) mod fixture;
#[cfg(test)]
#[path = "resumetrust_tests.rs"]
mod tests;
