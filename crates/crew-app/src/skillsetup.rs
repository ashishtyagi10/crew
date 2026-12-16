//! `crew skill setup | status | remove` (resume plan B2, B4): put crew's
//! stub skill and its hooks in place for Claude Code or Codex, say whether
//! they are there, and take them out again. Opt-in only: nothing here runs
//! unless the user types it. This file holds the command line and `status`;
//! where the files go is `skilltarget`, the writing `skillchange`, the file
//! handling `skillfiles`.

use std::path::Path;

use crate::hookagent::Agent;
use crate::skillfiles::{read_settings, read_skill};
use crate::skillhookstate::{self, HookState};
use crate::skillstub::{self, StubState};

pub(crate) use crate::skilltarget::{account, project, Target};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verb {
    Setup,
    Status,
    Remove,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Opts {
    pub verb: Verb,
    pub agent: Agent,
    pub project: bool,
    pub dry_run: bool,
    pub force: bool,
}

/// `setup|status|remove [flags]` as options, or what is wrong with it.
pub(crate) fn parse(args: &[String]) -> Result<Opts, String> {
    let (verb, rest) = match args.split_first() {
        Some((v, rest)) => match v.as_str() {
            "setup" => (Verb::Setup, rest),
            "status" => (Verb::Status, rest),
            "remove" => (Verb::Remove, rest),
            _ => return Err("unknown command".into()),
        },
        None => return Err("unknown command".into()),
    };
    let mut o = Opts {
        verb,
        agent: Agent::Claude,
        project: false,
        dry_run: false,
        force: false,
    };
    let mut it = rest.iter().map(String::as_str);
    while let Some(a) = it.next() {
        match a {
            "--project" => o.project = true,
            "--dry-run" if verb != Verb::Status => o.dry_run = true,
            "--force" if verb != Verb::Status => o.force = true,
            "--agent" => o.agent = agent(it.next())?,
            _ => match a.strip_prefix("--agent=") {
                Some(name) => o.agent = agent(Some(name))?,
                None => return Err(format!("unknown flag {a}")),
            },
        }
    }
    Ok(o)
}

fn agent(name: Option<&str>) -> Result<Agent, String> {
    match name {
        Some(n) => Agent::parse(n).ok_or_else(|| format!("unknown agent {n}; claude or codex")),
        None => Err("--agent needs a name: claude or codex".into()),
    }
}

/// One report line: the part, its word, the path and a note.
pub(crate) fn line(out: &mut String, part: &str, word: &str, path: &Path, note: &str) {
    out.push_str(&format!("{part:<6} {word:<9} {}{note}\n", path.display()));
}

fn stub_word(s: StubState) -> &'static str {
    match s {
        StubState::Current => "current",
        StubState::Outdated => "outdated",
        StubState::Missing => "missing",
        StubState::Foreign => "foreign",
    }
}

fn hook_word(s: HookState) -> &'static str {
    match s {
        HookState::Current => "current",
        HookState::Outdated => "outdated",
        HookState::Missing => "missing",
    }
}

pub(crate) const FOREIGN: &str = " (crew didn't write this skill; --force replaces SKILL.md)";

/// Run one verb against `t`: the text to print and the exit code (0 done or
/// all current, 1 refused, failed, or for `status` not all current).
pub(crate) fn run(t: &Target, o: Opts) -> (String, i32) {
    match o.verb {
        Verb::Status => status(t),
        Verb::Setup => crate::skillchange::setup(t, o),
        Verb::Remove => crate::skillchange::remove(t, o),
    }
}

fn status(t: &Target) -> (String, i32) {
    let mut out = String::new();
    let (md, others) = read_skill(t);
    let skill = skillstub::state(md.as_deref(), others);
    let note = if skill == StubState::Foreign {
        FOREIGN
    } else {
        ""
    };
    line(&mut out, "skill", stub_word(skill), &t.skill_md(), note);
    let hooks = match read_settings(&t.settings) {
        Ok(None) => Ok(HookState::Missing),
        Ok(Some((_, j))) => skillhookstate::state(t.agent, &j),
        Err(e) => Err(e),
    };
    match &hooks {
        Ok(h) => line(&mut out, "hooks", hook_word(*h), &t.settings, ""),
        Err(e) => line(
            &mut out,
            "hooks",
            "unreadable",
            &t.settings,
            &format!(": {e}"),
        ),
    }
    let all = skill == StubState::Current && hooks == Ok(HookState::Current);
    (out, if all { 0 } else { 1 })
}

#[cfg(test)]
#[path = "skillsetup_tests.rs"]
mod tests;
