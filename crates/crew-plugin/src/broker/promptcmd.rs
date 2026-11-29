//! `/<server>:<prompt> args` — an MCP server's prompt, typed like a skill.
//!
//! Claude Code, Gemini CLI and Cline surface a server's prompts as slash
//! commands; crew's slash door already runs `.md` playbooks (skills), so
//! prompts come through the same door rather than a new command. The line
//! becomes a task (the prompt's returned text) and goes to the intent router
//! like a typed message, exactly as a skill's body does.
//!
//! Precedence: a skill — crew's own or a `.claude/commands` file — with the
//! same name WINS over an MCP prompt. A person who wrote a playbook called
//! `docs:review` meant it, and a server (which may be someone else's) must not
//! be able to replace it by declaring a prompt of that name. The GUI rewrites
//! a skill name to `@skill:` before the line reaches the broker, so this
//! check covers the hosts that do not.
use std::sync::Arc;

use crate::broker::relay::msg;
use crate::broker::session::Session;
use crate::broker::skills::{self, Skill};
use crate::mcp::McpHost;
use crate::PluginEvent;

/// Prompt rows `/help` lists before `N more`.
const LISTED: usize = 30;

/// Whether `cmd` (no slash) could be a prompt: `server:prompt`. Such a line
/// calls a server, so it must run as a task, never inline on the stdin loop.
pub(crate) fn is_prompt(cmd: &str) -> bool {
    cmd.contains(':')
}

/// The task text for `/name rest`: the skill's body when one has the name,
/// else the MCP prompt's text. `None`: neither exists (not ours to answer).
pub(crate) fn task_for(
    mcp: &mut McpHost,
    skills: &[Skill],
    name: &str,
    rest: &str,
) -> Option<Result<String, String>> {
    if let Some(s) = skills.iter().find(|s| s.name == name) {
        return Some(Ok(format!("{}\n\n{rest}", s.body).trim_end().to_string()));
    }
    mcp.prompt_task(name, rest)
}

/// Handle `/name rest` where `name` has a `:`: run it as a task.
pub(crate) fn run(
    session: &mut Session,
    name: &str,
    rest: &str,
    tick_emit: &Arc<dyn Fn(PluginEvent) + Send + Sync>,
    emit: &mut dyn FnMut(PluginEvent) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let skills = skills::load();
    let got = task_for(&mut session.lock_mcp(), &skills, name, rest);
    match got {
        None => emit(msg(
            "agent smith",
            format!("unknown construct /{name} \u{2014} try /help"),
        )),
        Some(Err(why)) => emit(msg("agent smith", why)),
        Some(Ok(task)) => crate::broker::intent::route(&task, session, tick_emit, emit),
    }
}

/// `/help`, plus a block for the prompts of connected MCP servers that no
/// skill shadows. Without any, `HELP` byte for byte.
pub(crate) fn help(session: &Session) -> String {
    let skills = skills::load();
    let rows: Vec<String> = session
        .lock_mcp()
        .prompt_help()
        .into_iter()
        .filter(|(cmd, _)| !skills.iter().any(|s| s.name == *cmd))
        .map(|(_, line)| line)
        .collect();
    if rows.is_empty() {
        return crate::broker::commands::HELP.to_string();
    }
    let more = rows.len().saturating_sub(LISTED);
    let mut block = rows[..rows.len() - more].join("\n");
    if more > 0 {
        block.push_str(&format!("\n\u{2026} {more} more"));
    }
    format!(
        "{}mcp prompts (type one like a skill):\n{block}\n",
        crate::broker::commands::HELP
    )
}

#[cfg(test)]
#[path = "promptcmd_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "promptcmd_help_tests.rs"]
mod help_tests;
