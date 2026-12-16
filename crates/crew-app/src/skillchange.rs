//! `crew skill setup` and `crew skill remove`: work out each file's change,
//! refuse the whole run if any part is refused, then write (or with
//! `--dry-run` print the diff).

use std::path::PathBuf;

use crate::hookagent::Agent;
use crate::skilldiff::diff;
use crate::skillfiles::{read_settings, read_skill, write_file};
use crate::skillhooks;
use crate::skillhookstate::{self, HookState};
use crate::skilljson::Json;
use crate::skillsetup::{line, Opts, Target, FOREIGN};
use crate::skillstub::{self, StubState};

/// A change to one file: its path, old text (empty if none) and new text.
struct Change {
    path: PathBuf,
    old: String,
    new: String,
}

pub(crate) fn setup(t: &Target, o: Opts) -> (String, i32) {
    let mut out = String::new();
    let mut changes = Vec::new();
    let mut refused = false;

    let (md, others) = read_skill(t);
    let skill = skillstub::state(md.as_deref(), others);
    match skill {
        StubState::Current => line(&mut out, "skill", "current", &t.skill_md(), ""),
        StubState::Foreign if !o.force => {
            line(&mut out, "skill", "foreign", &t.skill_md(), FOREIGN);
            refused = true;
        }
        _ => changes.push(Change {
            path: t.skill_md(),
            old: md.unwrap_or_default(),
            new: skillstub::text(),
        }),
    }

    match read_settings(&t.settings) {
        Err(e) => {
            line(&mut out, "hooks", "refused", &t.settings, &format!(": {e}"));
            refused = true;
        }
        Ok(cur) => {
            let (old, root) = cur.unwrap_or_else(|| (String::new(), Json::Obj(Vec::new())));
            match skillhookstate::state(t.agent, &root)
                .and_then(|s| Ok((s, skillhooks::install(t.agent, &root)?)))
            {
                Err(e) => {
                    line(&mut out, "hooks", "refused", &t.settings, &format!(": {e}"));
                    refused = true;
                }
                Ok((HookState::Current, _)) => line(&mut out, "hooks", "current", &t.settings, ""),
                Ok((_, new)) => changes.push(Change {
                    path: t.settings.clone(),
                    old,
                    new: new.pretty(),
                }),
            }
        }
    }

    if refused {
        out.push_str("nothing written\n");
        return (out, 1);
    }
    let wrote = apply(&mut out, &changes, o.dry_run, "wrote");
    if wrote && !o.dry_run && !changes.is_empty() {
        out.push_str(trust(t.agent));
    }
    (out, if wrote { 0 } else { 1 })
}

/// What setup says once it has written: the approvals still to come.
fn trust(agent: Agent) -> &'static str {
    match agent {
        Agent::Claude => {
            "\
Claude Code reads hooks when a session starts: restart sessions already running.
In a folder you have not trusted yet, Claude Code asks before it runs them;
crew never edits trust settings.
"
        }
        Agent::Codex => {
            "\
Codex skips a new or changed hook until you trust it: open /hooks in Codex and
trust crew's SessionStart hook, then restart sessions already running.
Hooks are on unless config.toml says [features] hooks = false;
crew never edits trust settings or config.toml.
"
        }
    }
}

/// Write each change (or with `dry_run` print its diff); false if a write
/// failed. The skill file goes first, so a failed settings write leaves a
/// skill that works without hooks rather than hooks without a skill.
fn apply(out: &mut String, changes: &[Change], dry_run: bool, done: &str) -> bool {
    for c in changes {
        let part = if c.path.ends_with("SKILL.md") {
            "skill"
        } else {
            "hooks"
        };
        if dry_run {
            line(out, part, "would", &c.path, " change:");
            out.push_str(&diff(&c.old, &c.new));
            continue;
        }
        match write_file(&c.path, &c.new) {
            Ok(()) => line(out, part, done, &c.path, ""),
            Err(e) => {
                line(out, part, "failed", &c.path, &format!(": {e}"));
                return false;
            }
        }
    }
    true
}

pub(crate) fn remove(t: &Target, o: Opts) -> (String, i32) {
    let mut out = String::new();
    let mut refused = false;
    let mut delete_skill = false;
    let mut settings_change = None;

    let (md, others) = read_skill(t);
    match skillstub::state(md.as_deref(), others) {
        StubState::Missing => line(&mut out, "skill", "missing", &t.skill_md(), ""),
        StubState::Foreign if !o.force => {
            line(
                &mut out,
                "skill",
                "foreign",
                &t.skill_md(),
                " (crew didn't write it; --force deletes SKILL.md)",
            );
            refused = true;
        }
        StubState::Foreign if md.is_none() => line(&mut out, "skill", "missing", &t.skill_md(), ""),
        _ => delete_skill = true,
    }

    match read_settings(&t.settings) {
        Ok(None) => line(&mut out, "hooks", "missing", &t.settings, ""),
        Err(e) => {
            line(&mut out, "hooks", "refused", &t.settings, &format!(": {e}"));
            refused = true;
        }
        Ok(Some((old, root))) => match skillhooks::strip(t.agent, &root) {
            Err(e) => {
                line(&mut out, "hooks", "refused", &t.settings, &format!(": {e}"));
                refused = true;
            }
            Ok(new) if new == root => line(&mut out, "hooks", "missing", &t.settings, ""),
            Ok(new) => {
                settings_change = Some(Change {
                    path: t.settings.clone(),
                    old,
                    new: new.pretty(),
                })
            }
        },
    }

    if refused {
        out.push_str("nothing removed\n");
        return (out, 1);
    }
    if delete_skill {
        if o.dry_run {
            line(&mut out, "skill", "would", &t.skill_md(), " be deleted");
        } else if let Err(e) = std::fs::remove_file(t.skill_md()) {
            line(
                &mut out,
                "skill",
                "failed",
                &t.skill_md(),
                &format!(": {e}"),
            );
            return (out, 1);
        } else {
            // Only an empty folder goes; anything else in it stays.
            let _ = std::fs::remove_dir(&t.dir);
            line(&mut out, "skill", "removed", &t.skill_md(), "");
        }
    }
    let changes: Vec<Change> = settings_change.into_iter().collect();
    let ok = apply(&mut out, &changes, o.dry_run, "removed");
    (out, if ok { 0 } else { 1 })
}

#[cfg(test)]
#[path = "skillchange_tests.rs"]
mod tests;
