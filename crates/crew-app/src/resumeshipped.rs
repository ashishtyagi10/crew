//! crew's built-in trust rules (resume plan A5), in the same form as the
//! config's so they go through the same checks.
//!
//! `claude`: the flags are Claude Code 2.1.346's own (`claude --help`,
//! read 2026-12-14). Flags that shape the session come back; flags that
//! pick a session or start a task are dropped; print mode, output formats
//! and anything else not listed mean the pane is not resumed, as in Rex.
//! `--dangerously-skip-permissions` comes back (the user's decision of
//! 2026-12-06), and Settings changes that in one click.
//!
//! `codex`: no `flags`, so the command line it was started with is never
//! read and only `codex resume <uuid>` runs. Codex is not installed here,
//! so its flags were not read and none is trusted.
use std::collections::BTreeMap;

use crate::resumeconf::{FlagEntry, OneOrMany, RuleEntry, Values, Word};

/// What the built-in claude rule does with the skip-permissions flag.
pub(crate) const SKIP_PERMISSIONS_ACTION: &str = "keep";

const KEEP_NONE: &[&str] = &[
    "--allow-account-switch",
    "--allow-dangerously-skip-permissions",
    "--ax-screen-reader",
    "--bare",
    "--brief",
    "--chrome",
    "--dangerously-skip-permissions",
    "--disable-slash-commands",
    "--exclude-dynamic-system-prompt-sections",
    "--ide",
    "--no-chrome",
    "--restricted",
    "--safe-mode",
    "--strict-mcp-config",
    "--verbose",
];
const KEEP_ONE: &[&str] = &[
    "--agent",
    "--agents",
    "--append-system-prompt",
    "--autocompact",
    "--debug-file",
    "--effort",
    "--fallback-model",
    "--model",
    "-n",
    "--name",
    "--permission-mode",
    "--plugin-dir",
    "--plugin-url",
    "--remote-control-session-name-prefix",
    "--setting-sources",
    "--settings",
    "--system-prompt",
    "--system-prompt-snapshot",
];
const KEEP_MANY: &[&str] = &[
    "--add-dir",
    "--allowedTools",
    "--allowed-tools",
    "--betas",
    "--disallowedTools",
    "--disallowed-tools",
    "--mcp-config",
    "--tools",
];
const KEEP_OPTIONAL: &[&str] = &["-d", "--debug", "--prompt-suggestions", "--remote-control"];
const DROP_NONE: &[&str] = &["-c", "--continue", "--fork-session", "--bg", "--background"];
const DROP_ONE: &[&str] = &["--session-id"];
const DROP_OPTIONAL: &[&str] = &[
    "-r",
    "--resume",
    "--from-pr",
    "--teleport",
    "-w",
    "--worktree",
    "--tmux",
];
const DROP_MANY: &[&str] = &["--file"];

fn word(s: &str) -> Word {
    Word::One(s.to_string())
}

fn add(
    flags: &mut BTreeMap<String, FlagEntry>,
    names: &[&str],
    action: &str,
    values: Option<Values>,
) {
    for n in names {
        let action = if *n == crate::resumeconf::SKIP_PERMISSIONS {
            SKIP_PERMISSIONS_ACTION
        } else {
            action
        };
        let e = match &values {
            None => FlagEntry::Action(action.into()),
            Some(v) => FlagEntry::Full {
                action: action.into(),
                values: Some(v.clone()),
            },
        };
        flags.insert(n.to_string(), e);
    }
}

fn claude() -> RuleEntry {
    let mut f = BTreeMap::new();
    let (one, opt, many) = (
        Values::Count(1),
        Values::Word("optional".into()),
        Values::Word("many".into()),
    );
    add(&mut f, KEEP_NONE, "keep", None);
    add(&mut f, KEEP_ONE, "keep", Some(one.clone()));
    add(&mut f, KEEP_MANY, "keep", Some(many.clone()));
    add(&mut f, KEEP_OPTIONAL, "keep", Some(opt.clone()));
    add(&mut f, DROP_NONE, "drop", None);
    add(&mut f, DROP_ONE, "drop", Some(one));
    add(&mut f, DROP_OPTIONAL, "drop", Some(opt));
    add(&mut f, DROP_MANY, "drop", Some(many));
    RuleEntry {
        command: Some(vec![word("claude"), word("--resume"), word("<uuid>")]),
        dir: None,
        flags: Some(f),
        except: Some(OneOrMany::Many(
            ["mcp", "ultrareview", "attach", "agents"]
                .map(String::from)
                .to_vec(),
        )),
    }
}

fn codex() -> RuleEntry {
    RuleEntry {
        command: Some(vec![word("codex"), word("resume"), word("<uuid>")]),
        ..RuleEntry::default()
    }
}

/// The built-in rules by name.
pub(crate) fn entries() -> Vec<(&'static str, RuleEntry)> {
    vec![("claude", claude()), ("codex", codex())]
}
