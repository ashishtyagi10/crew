//! Plugin agents: a JSON manifest turns any headless CLI into a `/crew`
//! roster agent — no recompile. Manifests live in `~/.config/crew/agents/`
//! (user) and `./.crew/agents/` (project; wins on a name collision):
//! `{"name": "aider", "command": "aider", "args": ["--message", "{}"],
//! "role": "repo-wide edits"}`. `{}` in `args` is the message placeholder
//! (appended when absent); manifests whose command isn't installed are
//! dropped by the normal probe.
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::adapter::{Adapter, CliAdapter, Normalize};

/// One parsed manifest file.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Manifest {
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub role: String,
}

/// A manifest-defined agent: a [`CliAdapter`] plus the manifest's role hint.
pub(crate) struct PluginAgent {
    cli: CliAdapter,
    role: String,
}

impl Adapter for PluginAgent {
    fn name(&self) -> &str {
        self.cli.name()
    }

    fn role(&self) -> &str {
        &self.role
    }

    fn probe(&self) -> bool {
        self.cli.probe()
    }

    fn call(&self, body: &str, timeout: std::time::Duration) -> Result<String, String> {
        self.cli.call(body, timeout)
    }

    // A manifest whose command is a CLI crew knows (`codex`, `opencode`)
    // reviews in its read-only mode too; any other is `reviewguard`'s.
    fn call_read_only(&self, body: &str, timeout: std::time::Duration) -> Result<String, String> {
        self.cli.call_read_only(body, timeout)
    }

    fn hands_off(&self) -> bool {
        self.cli.hands_off()
    }
}

/// Build an agent from a manifest. `None` when the name or command is blank.
/// A missing `{}` placeholder is appended so the task always reaches the CLI.
pub(crate) fn from_manifest(m: Manifest) -> Option<PluginAgent> {
    // One legal-name authority (`crew_hive::agentname::slug`): the old
    // hand-rolled lowercase+hyphenate let `+`/`@` through, and such a name
    // could never be @-dialled anyway.
    let name = crew_hive::agentname::slug(&m.name)?;
    let command = m.command.trim().to_string();
    if command.is_empty() {
        return None;
    }
    let mut args = m.args;
    if !args.iter().any(|a| a.contains("{}")) {
        args.push("{}".into());
    }
    Some(PluginAgent {
        cli: CliAdapter {
            name,
            program: command,
            args,
            normalize: Normalize::Raw,
        },
        role: m.role.trim().to_string(),
    })
}

/// Every valid `.json` manifest in `dir`, sorted by file name. One that
/// will not parse is reported to the host's LOG, not dropped in silence: a
/// manifest with a stray comma used to mean an agent that never appeared,
/// with nothing anywhere saying why.
pub(crate) fn load_dir(dir: &Path) -> Vec<PluginAgent> {
    load_dir_with(dir, &mut |why| super::hostnote::status(true, why))
}

/// [`load_dir`] with the failure path explicit: `on_err` gets one
/// `agent manifest <file>: <err>` line per manifest that did not parse.
pub(crate) fn load_dir_with(dir: &Path, on_err: &mut dyn FnMut(String)) -> Vec<PluginAgent> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    paths.sort();
    paths
        .iter()
        .filter_map(|p| {
            let parsed = std::fs::read_to_string(p)
                .map_err(|e| e.to_string())
                .and_then(|text| {
                    serde_json::from_str::<Manifest>(&text).map_err(|e| e.to_string())
                });
            match parsed {
                Ok(m) => from_manifest(m),
                Err(e) => {
                    on_err(format!("agent manifest {}: {e}", p.display()));
                    None
                }
            }
        })
        .collect()
}

/// The project dir plugin manifests live under. Mirrors
/// `specialists::base_dir`/`sessionlog::base_dir`: `CREW_PROJECT_DIR`
/// overrides the process CWD — the seam tests use, since lib tests share one
/// CWD and cannot each chdir. Production never sets it: the broker's CWD
/// *is* the project.
fn base_dir() -> PathBuf {
    std::env::var("CREW_PROJECT_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
}

/// User + project plugin agents, a project manifest replacing a user one with
/// the same name.
pub(crate) fn load() -> Vec<PluginAgent> {
    load_at(&base_dir())
}

pub(crate) fn load_at(base: &Path) -> Vec<PluginAgent> {
    let mut all = dirs::config_dir()
        .map(|d| load_dir(&d.join("crew").join("agents")))
        .unwrap_or_default();
    for p in load_dir(&base.join(".crew").join("agents")) {
        match all.iter_mut().position(|a| a.name() == p.name()) {
            Some(i) => all[i] = p,
            None => all.push(p),
        }
    }
    all
}

/// Append every installed plugin agent to `agents`, skipping names the
/// roster already has (a manifest can't shadow an inbuilt agent). For anyone but the person at
/// the pane it is there and says why it does not start (`remotehands`).
pub(crate) fn append(agents: &mut Vec<Box<dyn Adapter>>, who: &super::approval::Requester) {
    append_from(load(), agents, who);
}

fn append_from(
    found: Vec<PluginAgent>,
    agents: &mut Vec<Box<dyn Adapter>>,
    who: &super::approval::Requester,
) {
    for p in found {
        let taken = agents
            .iter()
            .any(|a| a.name().eq_ignore_ascii_case(p.name()));
        if !taken && p.probe() {
            agents.push(match who.is_present_human() {
                true => Box::new(p),
                false => Box::new(super::remotehands::RemoteCli::manifest(p.cli)),
            });
        }
    }
}

#[cfg(test)]
#[path = "plugins_tests.rs"]
mod tests;
