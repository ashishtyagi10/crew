mod broker;
/// The action gate: who may fire an irreversible tool, and what silence means.
pub mod approval {
    pub use crate::broker::approval::*;
}
/// The append-only record of what crew did.
pub mod ledger {
    pub use crate::broker::ledger::*;
}
/// The manifest-defined HTTP integrations, as loaded: what crew can reach.
pub mod integration {
    pub use crate::broker::integration::{load, Auth, IntTool, Integration};
}
/// Tool tiering: what a tool can do to the world, and whether it can be undone.
pub mod tier {
    pub use crate::broker::tier::*;
}
/// What typed text means for a file edit asked about hunk by hunk (`1 3`, `-2`).
pub mod hunks {
    pub use crate::broker::hunkpicks::*;
}
pub mod credentials;
/// The command in a `!cmd` line, which the broker runs with no approval.
pub use crate::broker::shell_line;
/// Whether a reply is what a turn cut short had written, for a reader with only its text.
pub use crate::broker::{check_verdict, cut_short, log_note, unanswered, was_stopped};
/// The shell commands even auto-approve stops to ask about (pane autopilot
/// never approves one).
pub mod danger {
    pub use crate::broker::danger::of;
}
/// HTML read as text, the way `sys:fetch` reads a page: what the inbox shows
/// of a mail that came as HTML only.
pub mod html {
    pub use crate::broker::sysfetchtext::readable;
}
/// A `/review` finding read the way the broker checked it, so the pane draws
/// exactly the bullets `reviewfindings` kept and no second reading of them.
pub mod review {
    pub use crate::broker::reviewfindings::{finding, is_verdict, SEVERITIES};
}
mod approvalmode;
mod echo;
mod host;
pub mod lsp;
pub mod mcp;
pub mod metatag;
mod orchestrator;
mod protocol;
mod signinopt;
pub use broker::{
    active_provider, autopilot_decide, broker_constructs, construct_summary, direct_by_name,
    expand_alias, explain_output, known_adapters, no_provider_advice, no_provider_forms,
    parse_routing, run_broker_stdio, skills_list, suggest_command, suggest_far_command, Adapter,
    Broker, CliAdapter, DirectProvider, Envelope, Hop, HopKind, Normalize, Provider, Registry,
    Routing, RunStats, Skill, ToolRunner, DIRECT,
};
pub use echo::respond;
pub use host::{Plugin, BROKER_ENDED};
pub use orchestrator::plan;
pub use protocol::{AgentInfo, ApprovalMode, PluginCommand, PluginEvent, HEARTBEAT_MS};
pub use signinopt::SignInOption;
