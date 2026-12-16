//! The `[resume]` section of the config (resume plan A5): whether crew
//! resumes programs at all, and the trust rules that decide which reported
//! commands may run. The rule language is a small part of Rex's
//! (`customize/resume-rules.md`), so Rex's docs explain these files too:
//!
//! ```toml
//! [resume]
//! enabled = true    # false: panes restore as shells, nothing re-runs
//! defaults = true   # false: drop crew's built-in rules
//!
//! # A table without `command` changes one part of a built-in rule:
//! [resume.trust.claude.flags]
//! "--dangerously-skip-permissions" = "drop"
//!
//! # A table with `command` is a whole rule, replacing any built-in one:
//! [resume.trust.opencode]
//! command = ["opencode", "--session", "<id>"]
//! ```
//!
//! Built-in rules live in code ([`crate::resumeshipped`]), not in the
//! file, so a fix to them reaches people who never touched the section.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResumeConfig {
    /// Off: `/restore` brings panes back as shells in their folders.
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Off: only the rules written here count, no built-in one.
    #[serde(default = "yes")]
    pub defaults: bool,
    /// On: a `claude` that sent no report is resumed from Claude Code's
    /// own session files (`crate::claudesessionfile`). Off by default:
    /// those files are Claude Code's internals, and the hook
    /// (`crew skill setup`) makes this unnecessary.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub claude_files: bool,
    /// Rules by name, and changes to built-in ones, kept as written: a
    /// table of the wrong shape is a rule left out with a warning, never a
    /// config that fails to load, and the next save writes it back as is.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub trust: BTreeMap<String, toml::Value>,
}

impl Default for ResumeConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            defaults: true,
            claude_files: false,
            trust: BTreeMap::new(),
        }
    }
}

fn yes() -> bool {
    true
}

/// One `[resume.trust.<name>]` table. With `command` it is a whole rule;
/// without, each key it sets replaces that part of the built-in rule of
/// the same name, and each flag it names replaces that flag.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RuleEntry {
    /// The program (a name, an absolute path, or a list of either), then
    /// the words of the report: literals, a list of literals, or the
    /// matchers `<uuid>`, `<id>`, `<name>`, `<under:DIR>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<Vec<Word>>,
    /// Folders the program may be resumed in; empty is anywhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dir: Option<OneOrMany>,
    /// The flags the program may have been started with. A rule without
    /// `flags` trusts its command and nothing after it; with `flags`, a
    /// flag it does not list means the program is not resumed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flags: Option<BTreeMap<String, FlagEntry>>,
    /// Subcommands that are never resumed (`claude mcp`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub except: Option<OneOrMany>,
}

/// One word, or a list of them (`dir = "~/code"` or `dir = ["~/a", "/b"]`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

impl OneOrMany {
    pub(crate) fn words(&self) -> Vec<String> {
        match self {
            OneOrMany::One(w) => vec![w.clone()],
            OneOrMany::Many(ws) => ws.clone(),
        }
    }
}

/// One word of a rule's command: one string, or any one of several.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Word {
    One(String),
    Any(Vec<String>),
}

/// What a rule does with one flag: `"keep"`, `"drop"`, `"refuse"`,
/// `false` (refuse), or `{ action = "keep", values = 1 }`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FlagEntry {
    Action(String),
    Off(bool),
    Full {
        action: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        values: Option<Values>,
    },
}

/// How many arguments a flag takes: `1`, `"none"`, `"optional"`, `"many"`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Values {
    Count(i64),
    Word(String),
}

/// The flag the Settings switch is about.
pub(crate) const SKIP_PERMISSIONS: &str = "--dangerously-skip-permissions";

impl ResumeConfig {
    /// What resuming does with Claude Code's skip-permissions flag, as the
    /// rules in force say: `keep`, `drop` (also when the claude rule never
    /// reads the start line), or `refuse` (also when no rule is claude's).
    pub(crate) fn skip_permissions(&self) -> &'static str {
        let rules = crate::resumecompile::rules(self, &crate::resumepath::Host::here());
        let Some(claude) = rules.iter().find(|r| r.name == "claude") else {
            return "refuse";
        };
        match &claude.flags {
            None => "drop",
            Some(f) => f
                .get(SKIP_PERMISSIONS)
                .map_or("refuse", |f| f.action.word()),
        }
    }

    /// Set what resuming does with the skip-permissions flag. A change back
    /// to what the built-in rule says is removed rather than written; a
    /// whole rule of the user's that never reads flags is left alone, since
    /// giving it `flags` would make it refuse every other flag.
    pub(crate) fn set_skip_permissions(&mut self, action: &str) {
        use toml::Value;
        let empty = || Value::Table(toml::Table::new());
        let Some(rule) = self
            .trust
            .entry("claude".into())
            .or_insert_with(empty)
            .as_table_mut()
        else {
            return;
        };
        let whole = rule.contains_key("command");
        if whole && !rule.contains_key("flags") {
            return;
        }
        let Some(flags) = rule.entry("flags").or_insert_with(empty).as_table_mut() else {
            return;
        };
        match flags
            .get_mut(SKIP_PERMISSIONS)
            .and_then(Value::as_table_mut)
        {
            Some(full) => drop(full.insert("action".into(), action.into())),
            None => drop(flags.insert(SKIP_PERMISSIONS.into(), action.into())),
        }
        if !whole && action == crate::resumeshipped::SKIP_PERMISSIONS_ACTION {
            flags.remove(SKIP_PERMISSIONS);
            if flags.is_empty() {
                rule.remove("flags");
            }
            if rule.is_empty() {
                self.trust.remove("claude");
            }
        }
    }
}

#[cfg(test)]
#[path = "resumeconf_tests.rs"]
mod tests;
