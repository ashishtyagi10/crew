//! `crew skill`: what crew teaches the agents that run in its panes (resume
//! plan part B). `show` prints the guide; `setup`, `status` and `remove`
//! (`skillsetup`) install a stub skill that runs `show`, with crew's hooks.
//!
//! The guide lives in the binary, not in the installed skill file, so a crew
//! update changes what agents know without running setup again (as Rex's
//! skill does). It ends with one line about the pane `show` ran in.

use crate::hookagent::Agent;

/// The guide, as `crew skill show` prints it.
pub(crate) const GUIDE: &str = include_str!("skillguide.md");

pub(crate) const USAGE: &str = "\
usage: crew skill show                print the guide crew gives agents in its panes
       crew skill setup [--project] [--dry-run] [--force]
                                      install the crew-panes skill and crew's hooks
                                      (--project: this repo's .claude/, or .agents/ and .codex/)
       crew skill status [--project]  current, outdated, missing or foreign
       crew skill remove [--project] [--dry-run] [--force]
                                      take them out; other settings are left as they were
       --agent claude|codex           the agent: Claude Code (the default) or Codex
       --dry-run prints what would change; --force replaces or deletes a skill crew didn't write
exit 0 done (status: all current), 1 refused or not current, 64 bad command line";

/// Exit code for a bad command line (sysexits' EX_USAGE, as `crew status`).
const BAD_LINE: i32 = 64;

/// Run `crew skill <args>`; the process exit code.
pub(crate) fn run(args: &[String]) -> i32 {
    let here = std::env::var("CREW_PANE").ok();
    let (out, code) = answer(args, here.as_deref(), target);
    match code {
        0 => print!("{out}"),
        _ => eprint!("{out}"),
    }
    code
}

/// What `crew skill <args>` prints and its exit code, with `here` the
/// value of `$CREW_PANE` and `find` where setup goes (given `--project`).
pub(crate) fn answer(
    args: &[String],
    here: Option<&str>,
    find: impl Fn(bool, Agent) -> Option<crate::skillsetup::Target>,
) -> (String, i32) {
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["show"] => (format!("{GUIDE}\n{}\n", whereabouts(here)), 0),
        [] | ["help" | "--help" | "-h"] => (format!("{USAGE}\n"), 0),
        _ => match crate::skillsetup::parse(args) {
            Ok(o) => match find(o.project, o.agent) {
                Some(t) => crate::skillsetup::run(&t, o),
                None if o.project => ("crew skill: --project needs a git repo here\n".into(), 1),
                None => ("crew skill: no home folder to install into\n".into(), 1),
            },
            Err(e) => (format!("crew skill: {e}\n{USAGE}\n"), BAD_LINE),
        },
    }
}

/// Where setup goes for `agent`: this repo's folders with `--project`,
/// else the account's.
fn target(project: bool, agent: Agent) -> Option<crate::skillsetup::Target> {
    if project {
        return crate::skillsetup::project(agent, &std::env::current_dir().ok()?);
    }
    let var = match agent {
        Agent::Claude => "CLAUDE_CONFIG_DIR",
        Agent::Codex => "CODEX_HOME",
    };
    crate::skillsetup::account(
        agent,
        std::env::var(var).ok().as_deref(),
        dirs::home_dir().as_deref(),
    )
}

/// The guide's last line: the pane this agent is in, or that it is in none.
fn whereabouts(here: Option<&str>) -> String {
    match here.filter(|p| !p.is_empty()) {
        Some(p) => format!("You are in crew pane {p} ($CREW_PANE)."),
        None => "$CREW_PANE is not set: you are not in a crew pane.".into(),
    }
}

#[cfg(test)]
#[path = "skillcli_tests.rs"]
mod tests;
