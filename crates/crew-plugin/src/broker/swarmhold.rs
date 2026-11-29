//! The swarm's tool surface, less what only the relay can serve. `sys:decide`
//! files into the note, but only the relay injects that note into prompts and
//! shows the `◆ decided:` rows, so offered to a swarm worker it would answer
//! "noted" and nothing would ever read the note: a reply that lies.
use std::sync::Arc;

use crew_hive::tools::{todo::Checklist, StopCheck, ToolSpec, Tools};

/// The tool withheld, as `sys:` spells it.
const HELD: &str = "decide";

/// `tools` without [`HELD`]: not listed, not found, not callable.
pub(super) fn withhold(tools: Arc<dyn Tools>) -> Arc<dyn Tools> {
    Arc::new(Withheld(tools))
}

struct Withheld(Arc<dyn Tools>);

fn row(line: &str) -> bool {
    line.strip_prefix("- sys:")
        .and_then(|r| r.split_whitespace().next())
        .is_some_and(|n| n == HELD)
}

fn rows(text: String) -> String {
    let kept: Vec<&str> = text.lines().filter(|l| !row(l)).collect();
    kept.join("\n")
}

fn specs(all: Vec<ToolSpec>) -> Vec<ToolSpec> {
    let held = |s: &ToolSpec| s.server == "sys" && s.tool == HELD;
    all.into_iter().filter(|s| !held(s)).collect()
}

impl Tools for Withheld {
    fn hint(&self) -> String {
        rows(self.0.hint())
    }
    fn hint_for(&self, task: &str) -> String {
        rows(self.0.hint_for(task))
    }
    fn call(&self, server: &str, tool: &str, args: &str) -> Result<String, String> {
        match (server, tool) {
            ("sys", HELD) => Err("sys:decide is not offered here".into()),
            ("sys", "find_tools") => self.0.call(server, tool, args).map(rows),
            _ => self.0.call(server, tool, args),
        }
    }
    fn failed(&self, server: &str, tool: &str, output: &str) -> bool {
        self.0.failed(server, tool, output)
    }
    fn repeatable(&self, server: &str, tool: &str) -> bool {
        self.0.repeatable(server, tool)
    }
    fn specs(&self) -> Vec<ToolSpec> {
        specs(self.0.specs())
    }
    fn specs_for(&self, task: &str) -> Vec<ToolSpec> {
        specs(self.0.specs_for(task))
    }
    fn capabilities(&self) -> Vec<String> {
        self.0.capabilities()
    }
    fn note_for(&self, task: &str) -> Option<String> {
        self.0.note_for(task)
    }
    fn attachments(
        &self,
        server: &str,
        tool: &str,
        args: &str,
        output: &str,
    ) -> Vec<crew_hive::provider::Image> {
        self.0.attachments(server, tool, args, output)
    }
    fn checklist(&self) -> Option<&Checklist> {
        self.0.checklist()
    }
    fn take_spent(&self) -> crew_hive::Spent {
        self.0.take_spent()
    }
    fn stop(&self, answer: &str, held: bool) -> StopCheck {
        self.0.stop(answer, held)
    }
}

#[cfg(test)]
#[path = "swarmhold_tests.rs"]
mod tests;
