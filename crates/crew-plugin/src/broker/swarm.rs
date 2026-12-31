//! Default /crew execution: plan a plain message into a crew-hive task
//! graph and run it as a swarm on this worker thread, streaming chat
//! events plus raw Hive telemetry live — as the scheduler runs, not
//! buffered until it completes — for the host's companion graph pane.
//! `@agent` addressing bypasses this module (stdio routes it to the relay).
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use crew_hive::{
    budget_governor, AgentFactory, AgentId, Blackboard, Budget, EventBus, HiveEvent, Planner,
    Scheduler, TaskId, TaskState,
};

use crate::protocol::PluginEvent;

use super::relay::msg;
use super::session::Session;

/// Per-task output token cap for worker agents.
const WORK_MAX_TOKENS: u32 = 2048;
/// Fan-out for the offline stub planner.
const STUB_FANOUT: usize = 2;
/// The name a run-level `Loaded` event carries — the plan line's own sender.
const SWARM_LEAD: &str = "agent smith";

/// Entry point for a plain (unaddressed) chat task. `verify` is the router's
/// `VERIFY: yes`: the result is judged against the request when it ends.
pub(crate) fn run_task(
    task: &str,
    verify: bool,
    session: &Session,
    emit: &mut dyn FnMut(PluginEvent) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    run_task_on(
        task,
        verify,
        swarmconf::swarmtier::swarm_tier(),
        session,
        emit,
    )
}

/// [`run_task`] on a stated tier: the router passes the one the MODEL asked
/// for (`TIER: cheap`), already reconciled with the env knob's veto.
pub(crate) fn run_task_on(
    task: &str,
    verify: bool,
    tier: crew_hive::ModelTier,
    session: &Session,
    emit: &mut dyn FnMut(PluginEvent) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    // Skills first (matched on the raw task), the thread's recent turns next,
    // standing memory on top, a pending resume last (consumed once): freshest
    // and most specific nearest the goal. Each playbook is announced by the lead.
    let framed = super::skillframe::with_skills(task);
    for ev in super::skillframe::loaded_events(&framed.applied, SWARM_LEAD) {
        emit(ev)?;
    }
    let body = super::recall::ahead(session, &framed.body);
    let task_owned =
        super::sessionlog::fold_resume(session, &super::memory::with_memory(&body, task));
    super::sessionlog::append("user", task);
    let (planner, factory, budget, model, replan) = backend_at(swarmconf::tools_of(session), tier);
    // The lead's closing call and the judge run on routing's gates: keyless
    // and mock runs get neither, and the pane draws exactly what it drew before.
    let synth = swarmanswer::live();
    let judge = swarmverify::live(verify);
    // Agent smith is visibly at work while the planner decides — a blocking
    // call of a second or more that used to leave the pane with nothing
    // live between the routing line and the plan. The first thing the run
    // says (its plan, or why it had none) settles him.
    emit(PluginEvent::Activity {
        agent: SWARM_LEAD.into(),
        state: "thinking".into(),
        from: "user".into(),
    })?;
    let mut planning = true;
    let mut settled = |ev: PluginEvent| -> anyhow::Result<()> {
        if std::mem::take(&mut planning) {
            emit(PluginEvent::Activity {
                agent: SWARM_LEAD.into(),
                state: "idle".into(),
                from: String::new(),
            })?;
        }
        emit(ev)
    };
    // The lead's tools line rides on the emitter, said once per run.
    let mut emit = swarmcast::announcing(&session.toolpick, &mut settled);
    let reply = run_with_synth(
        &task_owned,
        planner,
        factory,
        budget,
        &model,
        Arc::clone(&session.cancel),
        replan,
        synth.as_deref(),
        judge.as_deref().map(swarmverify::Judge::new),
        &mut emit,
    )?;
    // What the user read, kept for the next turn (`None` = cancelled/unanswered)
    // and, past this session, joined into the recall graph.
    super::recall::record(&session.recall, task, reply.as_deref());
    super::thread::record(&session.thread, task, reply);
    Ok(())
}

/// [`run_with_synth`] with no closing call — the keyless shape, and the one every
/// test that pins the per-task event stream drives (production runs `run_task`).
#[cfg(test)]
#[allow(clippy::too_many_arguments)] // see `run_with_synth`
pub(crate) fn run_with(
    task: &str,
    planner: Arc<dyn Planner>,
    factory: Arc<dyn AgentFactory>,
    budget: Option<Budget>,
    model: &str,
    cancel: Arc<AtomicBool>,
    replan: Option<Arc<dyn Planner>>,
    emit: &mut dyn FnMut(PluginEvent) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    run_with_synth(
        task, planner, factory, budget, model, cancel, replan, None, None, emit,
    )
    .map(|_| ())
}

/// Injectable core: plan `task`, execute the graph, translate events.
/// `model` is the slug serving this run's API agents (empty when unknown —
/// stub/keyless runs); it stamps the re-emitted roster so the host's footer
/// can show what is serving right now. `replan`, when set (real-provider
/// runs — see `swarmconf::backend`), lets the scheduler re-plan the
/// remainder once on the first task failure. `synth` is the lead's closing
/// call (`swarmanswer`): `None` means no answer line, ever. `verify` is the
/// judge (`swarmverify`): `None` means the run ends unjudged; a `NOT MET`
/// verdict runs this same function once more on the revision it names.
/// Returns the answer the pane showed (`swarmturn`); `None` = cancelled, or failed unanswered.
#[allow(clippy::too_many_arguments)] // the run's full configuration, injected by tests piecewise
pub(crate) fn run_with_synth(
    task: &str,
    planner: Arc<dyn Planner>,
    factory: Arc<dyn AgentFactory>,
    budget: Option<Budget>,
    model: &str,
    cancel: Arc<AtomicBool>,
    replan: Option<Arc<dyn Planner>>,
    synth: swarmanswer::Synth<'_>,
    verify: swarmverify::Verify<'_>,
    emit: &mut dyn FnMut(PluginEvent) -> anyhow::Result<()>,
) -> anyhow::Result<Option<String>> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;

    // NB: nothing is emitted before `HivePlan` so the host opens its companion
    // graph pane on the very first event of a swarm run (see `run_with` tests).
    // What planning cost is kept for the run's total: no worker made the call.
    let (planned, planning) = rt.block_on(planner.plan_spent(task));
    let graph = match planned {
        Ok(g) => g,
        Err(e) => degraded(task, &e, emit)?,
    };

    let tasks: Vec<crew_hive::TaskSpec> = graph.tasks().to_vec();
    // Titles are not collected here: `HivePlan` already carries them, and
    // handing `translate` titles is what let an agent be named after its task.
    let specialties: HashMap<TaskId, String> =
        tasks.iter().map(|t| (t.id, t.specialty.clone())).collect();
    emit(PluginEvent::HivePlan {
        tasks: tasks.clone(),
    })?;
    swarmcast::announce(&tasks, model, emit)?;

    // Execute: scheduler + optional budget governor + bus drain, all on this
    // thread's runtime (the pattern proven in crew-app/src/swarm/bridge.rs).
    let board = Blackboard::new();
    let bus = EventBus::new(EventBus::DEFAULT_CAPACITY);
    let mut sub = bus.subscribe();
    let governor = budget.map(|b| budget_governor(bus.clone(), b, Arc::clone(&cancel)));
    // The width follows the plan (see `swarmwidth`), not a constant.
    let width = swarmwidth::concurrency_for(&graph);
    let mut sched = Scheduler::new(
        graph.clone(),
        board.clone(),
        bus,
        Arc::clone(&factory),
        width,
    )
    .with_cancel(Arc::clone(&cancel));
    if let Some(rp) = &replan {
        sched = sched.with_replan(task, Arc::clone(rp));
    }

    // Drain the bus and emit LIVE while the scheduler runs — join! interleaves
    // the three futures on this current-thread runtime, so each event reaches
    // the host as it happens instead of after the run (frozen-looking runs).
    let mut agent_task: HashMap<u64, TaskId> = HashMap::new();
    // One TextGate per agent id, plus the run clock they pace against —
    // `translate` has neither, so both are threaded in (see its doc comment).
    let mut gates: HashMap<u64, crate::broker::tick::TextGate> = HashMap::new();
    let run_start = std::time::Instant::now();
    let mut tally = swarmtally::Tally::new(tasks.len());
    tally.spend(planning);
    let mut lost = swarmgap::Reasons::default();
    let mut lagged_total: u64 = 0;
    let mut emit_err: Option<anyhow::Error> = None;
    let outcome = rt.block_on(async {
        let drain = async {
            loop {
                match sub.recv().await {
                    Ok(ev) => {
                        lost.observe(&ev); // why a task failed (`swarmgap`)
                        if emit_err.is_some() {
                            continue; // keep consuming so the scheduler finishes
                        }
                        // Sums for the aggregate Stats, and the one note the
                        // tally speaks (the tool pool ran dry) — said BEFORE
                        // the event that emptied it is forwarded, so the
                        // pane reads the why above the refused call.
                        let mut r = match tally.observe(&ev) {
                            Some(note) => emit(note),
                            None => Ok(()),
                        };
                        // Which variants cross the wire, and how a tool
                        // result is bounded, is `swarmmsg::forwarded`'s call.
                        r = r.and_then(|()| match swarmmsg::forwarded(&ev) {
                            Some(event) => emit(PluginEvent::Hive { event }),
                            None => Ok(()),
                        });
                        r = r.and_then(|()| {
                            for out in translate(
                                &ev,
                                &specialties,
                                &mut agent_task,
                                &mut gates,
                                run_start.elapsed().as_millis() as u64,
                            ) {
                                emit(out)?;
                            }
                            Ok(())
                        });
                        if let Err(e) = r {
                            emit_err = Some(e);
                        }
                    }
                    // Skipping keeps the run alive, but the skips must not
                    // be silent: per-task tokens/cost under-count after a
                    // gap, and the user should know why.
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                        lagged_total += n;
                        continue;
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        };
        match governor {
            Some(g) => tokio::join!(sched.run(), drain, g).0,
            None => tokio::join!(sched.run(), drain).0,
        }
    });
    if let Some(e) = emit_err {
        return Err(e);
    }
    tally.spend(outcome.replan_spent);
    if lagged_total > 0 {
        emit(msg("agent smith", lagged_note(lagged_total)))?;
    }

    // The lead's closing word. On a run that finished anything it is the ONE
    // answer, when the sinks' replies are not already it or tasks failed
    // (`swarmanswer`, `swarmgap`), then the verdict when a judge sits
    // (`swarmverify`); on a cancellation or a failure, the status line, since
    // neither is otherwise obvious. Never a "swarm done": that would be chrome.
    let cancelled = cancel.load(std::sync::atomic::Ordering::Relaxed);
    let gap = lost.gap(&graph, &outcome.failed);
    let mut revise = None;
    let (mut reply, mut unmerged) = (None, None);
    if !cancelled && (gap.is_empty() || !outcome.done.is_empty()) {
        let results = rt.block_on(board.gather(&outcome.done));
        let (answer, spent) = swarmanswer::combine(task, &graph, &results, &gap, synth, emit)?;
        tally.spend(spent);
        // A partial run is not judged: its answer already says what is missing,
        // and a NOT MET would send the whole crew back to redo what succeeded.
        if let Some(judge) = verify.filter(|_| gap.is_empty()) {
            let answer = answer.as_deref();
            let (next, spent) = swarmverify::verdict(task, &graph, &results, answer, judge, emit)?;
            tally.spend(spent);
            revise = next;
        }
        unmerged = swarmturn::unmerged(answer.as_deref(), &graph, &results, &gap);
        reply = swarmturn::reply(answer, &graph, &results, &gap);
    } else if !cancelled {
        // Nothing finished. In a revision the pass before it did, and its cards are no answer now.
        unmerged = swarmturn::unmerged(None, &graph, &[], &gap);
    }
    let summary = swarmanswer::closing_line(&outcome, cancelled);
    // One aggregate Stats for the whole run (empty `agent` = turn-total, per
    // the field docs in protocol.rs) so the chat header's token/cost meter
    // and stdio's per-task counter aren't left empty for swarm runs. It is
    // every call of the run: the workers' from the bus, and the plan, a
    // re-plan, the closing answer and the verdict, which no worker made.
    emit(super::zerostat::turn_total(
        outcome.done.len() as u32,
        tally.tokens,
        (tally.tok_in, tally.tok_out, tally.cost),
        Some(outcome.tool_rounds),
    ))?;
    if let Some(summary) = summary {
        emit(msg("agent smith", summary))?;
    }
    // A `NOT MET` verdict sends the crew back once, through the same planner,
    // factory and closing call; that pass settles the turn's activity itself.
    if let Some((revised, verify)) = revise {
        return run_with_synth(
            &revised, planner, factory, budget, model, cancel, replan, synth, verify, emit,
        );
    }
    // The last card is one worker's part: what the whole answer is goes to whoever wants one.
    if let Some(answer) = unmerged {
        emit(answer)?;
    }
    emit(PluginEvent::Activity {
        agent: String::new(),
        state: "idle".into(),
        from: String::new(),
    })?;
    Ok(reply)
}

#[path = "swarmconf.rs"]
pub(crate) mod swarmconf;
use swarmconf::{backend_at, degraded, lagged_note};
#[path = "swarmmsg.rs"]
mod swarmmsg;
use swarmmsg::translate;
#[path = "swarmanswer.rs"]
mod swarmanswer;
#[path = "swarmcast.rs"]
mod swarmcast;
#[path = "swarmgap.rs"]
mod swarmgap;
#[path = "swarmstream.rs"]
mod swarmstream;
#[path = "swarmtally.rs"]
mod swarmtally;
#[path = "swarmturn.rs"]
mod swarmturn;
#[path = "swarmverify.rs"]
mod swarmverify;
#[path = "swarmwidth.rs"]
mod swarmwidth;

#[cfg(test)]
#[path = "swarmbudget_tests.rs"]
mod budget_tests;
#[cfg(test)]
#[path = "swarmcap_tests.rs"]
mod cap_tests;
#[cfg(test)]
#[path = "swarmmemory_tests.rs"]
mod memory_tests;
#[cfg(test)]
#[path = "swarmreplanspent_tests.rs"]
mod replan_spent_tests;
#[cfg(test)]
#[path = "swarmreplan_tests.rs"]
mod replan_tests;
#[cfg(test)]
#[path = "swarmspent_tests.rs"]
mod spent_tests;
#[cfg(test)]
#[path = "swarm_tests.rs"]
mod tests;
