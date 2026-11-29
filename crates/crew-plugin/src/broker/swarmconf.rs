//! Swarm run configuration: provider-driven backend selection and the small
//! helpers `swarm::run_task`/`run_with` lean on. Split from `swarm.rs` to
//! keep that file inside the line cap as re-planning wired in. A child of
//! `swarm`, so `broker` items are reached through `crate::broker::`.
use std::sync::Arc;

use crew_hive::agent::StubFactory;
use crew_hive::steers::Steers;
use crew_hive::{
    AgentFactory, Budget, LlmPlanner, ModelTier, PlanError, Planner, StubPlanner, TaskGraph, TaskId,
};

use super::{STUB_FANOUT, WORK_MAX_TOKENS};
use crate::protocol::PluginEvent;

#[path = "swarmhold.rs"]
mod swarmhold;
#[path = "swarmtier.rs"]
pub(crate) mod swarmtier;

/// The session's tools for the swarm, less `sys:decide` (only the relay reads it).
pub(super) fn tools_of(session: &super::Session) -> Option<Arc<dyn crew_hive::Tools>> {
    tools_with_sys(session, crate::broker::systools::enabled())
}

fn tools_with_sys(session: &super::Session, sys: bool) -> Option<Arc<dyn crew_hive::Tools>> {
    session.tools_with_sys(sys).map(swarmhold::withhold)
}
/// Pick planner/factory/budget/replanner from provider discovery: real LLM
/// planning on a discovered provider, serving at [`swarmtier::swarm_tier`]
/// (Standard, unlike the one-shot asks); deterministic stubs when keyless. The
/// mock provider (GUI harness) plans with stubs but executes through the
/// mock, so replies stay deterministic while the full pipeline runs. The
/// REPLANNER is `Some` only on the real-provider arm — keyless and mock runs
/// keep pure cascade-cancel on failure, exactly as before.
///
/// `tools` is the session's surface (see [`Session::tools`]), attached to the
/// REAL-PROVIDER arm only: the stub factory has no model to decide with, and
/// the mock arm must stay byte-deterministic for the GUI harness (a mock reply
/// ending in `@tool` would run shell commands in a screenshot test). `None`
/// leaves the swarm as it was before tools existed.
pub(super) type Backend = (
    Arc<dyn Planner>,
    Arc<dyn AgentFactory>,
    Option<Budget>,
    String,
    Option<Arc<dyn Planner>>,
);

/// The sidecar command, if one is configured AND runnable. `CREW_SIDECAR` is a command line —
/// `python3 -m crew_langgraph` — and it is opt-in in every direction: unset by default, probed
/// before it is spawned, and reported by `/doctor` either way.
pub(super) fn sidecar_command() -> Option<(String, Vec<String>)> {
    let raw = std::env::var("CREW_SIDECAR").ok()?;
    let (program, args) = crew_hive::worker::stdio::parse_command(&raw)?;
    crew_hive::worker::stdio::probe(&program).then_some((program, args))
}

/// The sidecar factory, when one is configured, runnable, and starts.
///
/// A failure to spawn falls back to crew's own agents rather than failing the task: the sidecar
/// is an engine BEHIND the bridge, never crew's spine, and a machine that lost its Python must
/// go on working exactly as it did before. It says so on stderr, where the broker's log is.
fn sidecar_factory(
    tools: &Option<Arc<dyn crew_hive::tools::Tools>>,
) -> Option<Arc<dyn AgentFactory>> {
    let (program, args) = sidecar_command()?;
    match crew_hive::worker::stdio::StdioTransport::spawn(&program, &args) {
        Ok(t) => Some(Arc::new(
            crew_hive::RemoteFactory::new(Arc::new(t)).with_tools(tools.clone()),
        )),
        Err(e) => {
            eprintln!("crew: could not start the sidecar `{program}`: {e} — running natively");
            None
        }
    }
}

/// The swarm's planner, worker factory, budget, model name and re-planner,
/// resolved on `tier` — the session default (`swarmtier::swarm_tier`) unless
/// the model asked for the cheap one (`intent::Hints::tier`).
pub(super) fn backend_at(
    tools: Option<Arc<dyn crew_hive::tools::Tools>>,
    tier: crew_hive::ModelTier,
) -> Backend {
    match crate::broker::discover::provider_and_model_for(tier) {
        None => (
            Arc::new(StubPlanner {
                fanout: STUB_FANOUT,
            }),
            Arc::new(StubFactory),
            None,
            String::new(),
            None,
        ),
        Some((provider, model)) if model == "mock" => (
            Arc::new(StubPlanner {
                fanout: STUB_FANOUT,
            }),
            Arc::new(crew_hive::ApiFactory::new(provider, WORK_MAX_TOKENS)),
            None,
            model,
            None,
        ),
        Some((provider, model)) => {
            // Every call of the run, the planner's included, is held at the
            // task's spend cap (`spendcap`); the run's own $1 governor below
            // stays only for a task with no cap, so asking replaces killing.
            let provider = crate::broker::spendcapwrap::wrap_swarm(provider, &model);
            let planner: Arc<dyn Planner> = Arc::new(
                LlmPlanner {
                    provider: Arc::clone(&provider),
                    tier: ModelTier::Standard,
                    model: None,
                    capabilities: Vec::new(),
                }
                .with_model(model.clone())
                // The planner runs once, before there are tasks, so it never sees a tool
                // hint; this is how it learns a goal is reachable at all.
                .with_capabilities(tools.as_ref().map(|t| t.capabilities()).unwrap_or_default()),
            );
            // The sidecar replaces the AGENTS, never the planner: crew decomposes the goal and
            // owns the tools and the gate, and the engine behind the bridge runs the tasks.
            let factory: Arc<dyn AgentFactory> = match sidecar_factory(&tools) {
                Some(f) => f,
                None => {
                    let mut f = crew_hive::ApiFactory::new(provider, WORK_MAX_TOKENS)
                        .with_model(model.clone())
                        // What the user types mid-run, read by every worker.
                        .with_steers(Steers::new(crate::broker::steer::take))
                        // A failed check read by a second model, as a relay turn's is.
                        .with_advisor(crate::broker::advise::find(), crate::broker::advise::say())
                        .with_check_after(crate::broker::advise::check_after());
                    if let Some(t) = tools {
                        f = f.with_tools(t);
                    }
                    if let Some(card) = crate::broker::projectcard::block() {
                        f = f.with_preamble(card);
                    }
                    Arc::new(f)
                }
            };
            (
                Arc::clone(&planner),
                factory,
                crate::broker::spendcap::current()
                    .is_none()
                    .then_some(Budget {
                        max_micros_usd: Budget::DEFAULT_MICROS_USD,
                    }),
                model,
                Some(planner),
            )
        }
    }
}

/// The graph a run falls back to when planning fails: one task carrying the
/// whole message, so chat never dead-ends. Says so in the pane first — the
/// failure is the user's to know — and settles the turn's activity, since the
/// planner's own never fires.
pub(super) fn degraded(
    task: &str,
    err: &PlanError,
    emit: &mut dyn FnMut(PluginEvent) -> anyhow::Result<()>,
) -> anyhow::Result<TaskGraph> {
    emit(crate::broker::relay::msg(
        "agent smith",
        format!("planning failed ({err}) — answering directly"),
    ))?;
    emit(PluginEvent::Activity {
        agent: String::new(),
        state: "idle".into(),
        from: String::new(),
    })?;
    let single = crew_hive::TaskSpec {
        id: TaskId(0),
        title: "reply".into(),
        agent: crew_hive::AgentKind::Api { system: None },
        model: ModelTier::Standard,
        deps: vec![],
        prompt: task.to_owned(),
        specialty: String::new(),
        expertise: String::new(),
    };
    Ok(TaskGraph::new(vec![single]).expect("single task graph is valid"))
}

/// Transcript note for a telemetry overflow: the run finished, but `n`
/// events never reached the pane, so its per-task stats under-count.
pub(super) fn lagged_note(n: u64) -> String {
    format!(
        "telemetry gap: {n} event{} dropped (bus overflow) \u{2014} task stats may under-count",
        if n == 1 { "" } else { "s" }
    )
}

#[cfg(test)]
#[path = "swarmconf_tests.rs"]
mod tests;
