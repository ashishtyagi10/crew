//! Where `crew skill setup` puts an agent's skill and hooks (resume plan
//! B2, B4).
//!
//! Claude Code's files are `$CLAUDE_CONFIG_DIR` (else `~/.claude`)
//! `/skills/crew-panes/SKILL.md` and `settings.json`; `--project` uses the
//! repo's `.claude/` instead. Codex reads skills from `~/.agents/skills`
//! (whatever `CODEX_HOME` says) and hooks from `$CODEX_HOME/hooks.json`
//! (else `~/.codex`); `--project` uses the repo's `.agents/skills` and
//! `.codex/hooks.json` (Codex's docs, read 2026-12-15). Every function
//! takes its [`Target`], so tests never touch a real agent folder.

use std::path::{Path, PathBuf};

use crate::hookagent::Agent;
use crate::skillstub;

/// Where one setup goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Target {
    pub agent: Agent,
    /// The skill's folder, `…/skills/crew-panes`.
    pub dir: PathBuf,
    /// The file holding the hooks: settings.json or hooks.json.
    pub settings: PathBuf,
}

impl Target {
    /// Claude Code's files in its folder `claude`.
    pub(crate) fn under(claude: &Path) -> Target {
        Target {
            agent: Agent::Claude,
            dir: claude.join("skills").join(skillstub::NAME),
            settings: claude.join("settings.json"),
        }
    }

    /// Codex's files: the skill under `agents` (a `.agents` folder), the
    /// hooks in its folder `codex`.
    pub(crate) fn codex(agents: &Path, codex: &Path) -> Target {
        Target {
            agent: Agent::Codex,
            dir: agents.join("skills").join(skillstub::NAME),
            settings: codex.join("hooks.json"),
        }
    }

    pub(crate) fn skill_md(&self) -> PathBuf {
        self.dir.join("SKILL.md")
    }
}

/// The account's files for `agent`. `config_dir` is the agent's folder
/// variable (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`) when set.
pub(crate) fn account(
    agent: Agent,
    config_dir: Option<&str>,
    home: Option<&Path>,
) -> Option<Target> {
    let set = config_dir.filter(|d| !d.is_empty()).map(Path::new);
    match agent {
        Agent::Claude => match set {
            Some(d) => Some(Target::under(d)),
            None => home.map(|h| Target::under(&h.join(".claude"))),
        },
        Agent::Codex => {
            let h = home?;
            let codex = set.map_or_else(|| h.join(".codex"), Path::to_path_buf);
            Some(Target::codex(&h.join(".agents"), &codex))
        }
    }
}

/// `agent`'s folders in the repo `cwd` is in (the nearest folder up with a
/// `.git`); `None` outside a repo.
pub(crate) fn project(agent: Agent, cwd: &Path) -> Option<Target> {
    let root = cwd.ancestors().find(|d| d.join(".git").exists())?;
    Some(match agent {
        Agent::Claude => Target::under(&root.join(".claude")),
        Agent::Codex => Target::codex(&root.join(".agents"), &root.join(".codex")),
    })
}
