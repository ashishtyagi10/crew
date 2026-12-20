//! What a tool can DO TO THE WORLD, which is a different question from what it is for.
//!
//! An assistant that reaches everyday life — mail, calendars, money, someone's front door —
//! needs one place that answers "can this be undone?" before it fires. That answer cannot live
//! in each tool's own code, because the tools that matter most will be MCP servers written by
//! other people. So it lives here, as a classification the daemon's gate reads.
//!
//! The tiers are deliberately about REVERSIBILITY, not danger. "Delete a temp file" and "wire
//! money" are both irreversible; the gate asks about both and lets the human weigh them.
use crate::mcp::McpTool;

/// How far a tool's effects reach, and whether they can be taken back.
#[derive(Debug, PartialEq, Eq, Clone, Copy, PartialOrd, Ord)]
pub enum Tier {
    /// Observes only. Nothing outside crew changes.
    Read,
    /// Changes something that can be put back the way it was, by us, without asking anyone.
    Reversible,
    /// Cannot be undone by us: it left the machine, told a person, spent money, or destroyed
    /// something. Every one of these must be approved before it fires.
    Irreversible,
}

impl Tier {
    /// Observes only: what a call approved this way may do is bounded by that.
    pub fn is_read(self) -> bool {
        self == Tier::Read
    }

    /// Human word, for prompts and the ledger.
    pub fn label(self) -> &'static str {
        match self {
            Tier::Read => "read",
            Tier::Reversible => "reversible",
            Tier::Irreversible => "irreversible",
        }
    }

    /// Does firing this need a human to say yes first?
    pub fn needs_approval(self) -> bool {
        self == Tier::Irreversible
    }
}

/// The built-in `sys` surface, classified. Exhaustive by construction: [`sys_tier`] returns
/// `None` for anything not listed, and a test walks [`crate::broker::systools::tools`] and fails
/// on a `None` — so a fifth sys tool cannot ship unclassified.
///
/// `write_file` is REVERSIBLE rather than irreversible on purpose: it changes a file on the
/// user's own disk, which is recoverable in a way that sending a message to another human is
/// not. `run` is irreversible because a shell command is a blank cheque — `rm -rf`, `git push`,
/// `curl`. It is the one built-in that can do anything at all, so it is the one that asks.
pub fn sys_tier(tool: &str) -> Option<Tier> {
    Some(match tool {
        "read_file" | "list_dir" | "grep" | "glob" | "find_tools" => Tier::Read,
        // It reads one file, as `read_file` does, and says less about it.
        "outline" => Tier::Read,
        // A nested agent that can only call the read tools above
        // (`sysexplore::ALLOWED`): it changes nothing, so read-only mode keeps it.
        "explore" => Tier::Read,
        // The task's own checklist: it lives in crew for the length of the
        // task and touches nothing outside it (`crew_hive::tools::todo`).
        "todo" => Tier::Read,
        // The task's own decisions note (`decide`): it is crew's state alone.
        "decide" => Tier::Read,
        // Crew's project memory, read: no write (`recall::known::know`).
        "know" => Tier::Read,
        // A GET changes nothing out there, and the private-network guard
        // (`sysfetch::is_private`) is what keeps "nothing" true on a machine
        // that sits inside a network of things that answer anyone.
        "fetch" => Tier::Read,
        // A search reads a public index and changes nothing, so read-only
        // mode keeps it — the URL guard that makes that true for `fetch`
        // covers this too, since it goes out through the same door.
        "search" => Tier::Read,
        // git's own looking subcommands, run without a shell and with every
        // argument that writes a file or runs a program refused
        // (`sysgitargs::REFUSED`) — history is read, not changed.
        "git" => Tier::Read,
        "write_file" => Tier::Reversible,
        // Same tier as the whole-file write it replaces: it changes a file
        // that was already there, and the checkpoint that can undo one can
        // undo the other.
        "edit" => Tier::Reversible,
        "run" => Tier::Irreversible,
        // The same blank cheque as `run`, only kept alive: it asks, and
        // read-only mode refuses it.
        "spawn" => Tier::Irreversible,
        // Looking at, and stopping, a process this task itself started
        // (`sysbg` only knows the task's own ids), so neither asks.
        "logs" | "kill" => Tier::Read,
        _ => return None,
    })
}

/// The tier of any tool on the `@tool server:name` surface.
///
/// An MCP server crew has never seen before gets [`Tier::Irreversible`]: we do not know what it
/// does, and "unknown" must mean "ask" rather than "go ahead". The cost of that default is a
/// prompt; the cost of the other default is an assistant that mailed something on your behalf
/// because nobody had written a rule yet.
pub fn tier_of(server: &str, tool: &str) -> Tier {
    match server {
        "sys" => sys_tier(tool).unwrap_or(Tier::Irreversible),
        // Language intelligence is read-only by construction: hover,
        // definition, references and diagnostics observe a project and
        // change nothing, so an agent asking what a symbol is never has to
        // wait on an approval prompt for it.
        "lsp" => Tier::Read,
        _ => Tier::Irreversible,
    }
}

/// [`tier_of`] for a tool on a connected MCP server, which asks the host one
/// thing the names cannot tell: crew's own `list_resources` / `read_resource`
/// (`mcp::resourcetools`) only look at what a server exposes, so they are
/// [`Tier::Read`] and never stop for approval, where every other MCP tool
/// stays [`Tier::Irreversible`]. A server's OWN tool of the same name is not
/// crew's, and stays unknown (`is_resource_tool` checks the descriptor).
pub fn tier_in(host: &std::sync::Mutex<crate::mcp::McpHost>, server: &str, tool: &str) -> Tier {
    let base = tier_of(server, tool);
    let ours = base == Tier::Irreversible
        && !matches!(server, "sys" | "lsp")
        && host
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_resource_tool(server, tool);
    if ours {
        Tier::Read
    } else {
        base
    }
}

/// Classify a whole tool descriptor.
pub fn tier_of_tool(t: &McpTool) -> Tier {
    tier_of(&t.server, &t.name)
}

/// Tools blocked by `CREW_SYS_MODE=readonly`: anything that is not [`Tier::Read`]. This used to
/// be a hand-kept `matches!(tool, "run" | "write_file")` beside the tier table — two lists of
/// mutating tools, one of which would eventually be updated without the other.
pub fn blocked_by_read_only(tool: &str) -> bool {
    sys_tier(tool).is_some_and(|t| t != Tier::Read)
}

#[cfg(test)]
#[path = "tier_tests.rs"]
mod tests;
