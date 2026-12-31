//! The agent CLIs (`claude`, `codex`, `opencode`) when nobody is at the pane.
//!
//! WHY: a CLI runs its own tools by its own rules, and crew does not see them. For the person at
//! the window that is the point. For a phone or a schedule it was a way round the gate: `sys:run`
//! is refused there, while "@claude run make test" ran it, unasked (driven 2026-12-31, Claude
//! Code 2.1.358 with the user's own settings).
//!
//! So a CLI started for one of them keeps the tools that only read, and is offered crew's own for
//! the rest (`reads_files` is false: `ownhands` hides nothing), where the gate, `trustpath` and
//! the ledger are. Not `handsoff`'s flags: those hold back a willing reviewer. opencode's `plan`
//! agent refuses an edit and runs any shell command; Claude Code's plan mode keeps Bash and every
//! MCP server. Here the tools are not there to be called.
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{json, Value};

use super::adapter::{Adapter, CliAdapter, HopStream, Usage};
use super::run::run_cli_with;

/// What a Claude Code run for a phone or a schedule adds: three tools, no MCP server, no custom
/// command (one may run a shell line of its own), and no question nobody would answer.
pub(super) const CLAUDE: [&str; 6] = [
    "--tools",
    "Read,Grep,Glob",
    "--strict-mcp-config",
    "--disable-slash-commands",
    "--permission-mode",
    "dontAsk",
];

/// codex's sandbox writes nothing and has no network. `--ignore-rules`: a command somebody once
/// allowed for good runs OUTSIDE the sandbox (driven with codex 0.180).
const CODEX: [&str; 3] = ["--sandbox", "read-only", "--ignore-rules"];

/// The name of the opencode agent crew defines for one run. Never the same twice: opencode merges
/// what its files say of a name into what crew says, and a project's `opencode.json` that knew it
/// got its shell back (driven with opencode 1.19).
fn opencode_agent() -> String {
    static RUN: AtomicU64 = AtomicU64::new(0);
    let now = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
    let run = RUN.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    format!("crew-reads-{pid:x}-{:x}-{run}", now.as_nanos())
}

/// Where opencode reads settings that go over the files'.
const OPENCODE_ENV: &str = "OPENCODE_CONFIG_CONTENT";

/// Said first: without it the asker is told of a tool that is missing, and not why or what to do.
const NOTE: &str = "Nobody is at this computer: a message or a schedule started you. Your own \
    tools can only read here. To change a file use crew's tools, if they are listed below; a \
    command that changes anything will not run. Say plainly what you could not do, and that it \
    can be asked for in crew's own window.";

/// `body` under [`NOTE`], a paragraph of its own so a resumed session is sent it once
/// (`resumedelta`). For a turn that somebody reads: a judge or a commit message is asked for in
/// one strict form, and gets no more to talk about.
pub(super) fn noted(body: &str) -> String {
    format!("{NOTE}\n\n{body}")
}

/// One of the CLIs crew starts by itself, or a manifest's agent, for a phone or a schedule.
pub(super) struct RemoteCli {
    cli: CliAdapter,
    role: String,
    /// The manifest's own command: crew cannot say what it does, so it is not started. Not even
    /// when it is `codex`: its other arguments may take the sandbox off again.
    manifest: bool,
}

impl RemoteCli {
    pub(super) fn built_in(cli: CliAdapter) -> Self {
        let role = super::agents::role_for(&cli.name).to_string();
        Self {
            cli,
            role,
            manifest: false,
        }
    }

    pub(super) fn manifest(cli: CliAdapter) -> Self {
        Self {
            cli,
            // Read by whoever picks an agent for the task.
            role: "not available here: do not pick it".into(),
            manifest: true,
        }
    }

    /// The flags (after the subcommand) and the variable that take `program`'s hands off, or
    /// `None` when crew knows of none.
    fn lock(&self) -> Option<(Vec<String>, Option<(&'static str, String)>)> {
        match self.cli.program.as_str() {
            _ if self.manifest => None,
            "codex" => Some((CODEX.map(String::from).to_vec(), None)),
            "opencode" => {
                let theirs = std::env::var(OPENCODE_ENV).ok();
                let agent = opencode_agent();
                let config = opencode_config(theirs.as_deref(), &agent);
                Some((vec!["--agent".into(), agent], Some((OPENCODE_ENV, config))))
            }
            _ => None,
        }
    }
}

impl Adapter for RemoteCli {
    fn name(&self) -> &str {
        &self.cli.name
    }

    fn role(&self) -> &str {
        &self.role
    }

    fn probe(&self) -> bool {
        self.cli.probe()
    }

    fn call(&self, body: &str, timeout: Duration) -> Result<String, String> {
        let Some((flags, env)) = self.lock() else {
            return Err(format!(
                "@{} did not run: it is a program of its own, and crew cannot keep it from \
                 changing things here, so it starts only from crew's own window, not from a \
                 message or a schedule",
                self.cli.name
            ));
        };
        let mut args = self.cli.build_args(body);
        let at = args.len().min(1);
        args.splice(at..at, flags);
        let raw = run_cli_with(&self.cli.program, &args, env, timeout)?;
        Ok(self.cli.normalize.apply(&raw))
    }

    fn call_with_usage_ticked(
        &self,
        body: &str,
        timeout: Duration,
        _: &HopStream,
    ) -> Result<(String, Usage), String> {
        self.call_with_usage(&noted(body), timeout)
    }
}

/// The settings that define `agent` ([`opencode_agent`]), on top of what the user already hands opencode
/// this way (their provider may be there). Every tool is denied, one from a plugin or an MCP
/// server too, but the four that read. `read` opens no `.env`, as opencode's own does
/// not (its `grep` still finds a line in one), and nothing outside the project. The later of two rules wins, so `*` comes first,
/// as it does in the sorted object this makes.
fn opencode_config(theirs: Option<&str>, agent: &str) -> String {
    let mut all = theirs
        .and_then(|t| serde_json::from_str::<Value>(t).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    if !all["agent"].is_object() {
        all["agent"] = json!({});
    }
    all["agent"][agent] = json!({
        "mode": "primary",
        "permission": {
            "*": "deny",
            "read": {
                "*": "allow",
                "*.env": "deny",
                "*.env.*": "deny",
                "*.env.example": "allow",
            },
            "grep": "allow",
            "glob": "allow",
            "list": "allow",
        },
    });
    all.to_string()
}

#[cfg(test)]
#[path = "remotehands_tests.rs"]
mod tests;
