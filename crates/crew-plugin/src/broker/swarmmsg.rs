//! HiveEvent → chat-facing PluginEvent translation for swarm runs — child
//! module of `swarm` (split for the 200-line cap).
use super::*;
use crate::broker::tick::{text_streaming_enabled, TextGate};

/// Chars of tool output a result card carries. Generous because the card is
/// FOLDED to one line until clicked — a long result costs scroll the reader
/// opted into, not scroll imposed on them — and bounded because the transcript
/// is held in memory and a `curl` of a large page has no ceiling of its own.
pub(super) const RESULT_CLIP: usize = 4_000;

/// Map one HiveEvent to chat-facing events. Raw `Hive` forwarding happens at
/// the call site; this returns only the human-readable translations.
///
/// Agents are named by their task's *specialty*, not its title: the roster
/// lights a row by matching the active name against a roster name, so a title
/// could never match. Titles still name the *work*, but they reach the app on
/// `HivePlan` — this translation is not given them at all, so naming an agent
/// after one is impossible here rather than merely discouraged.
///
/// `gates` holds one [`TextGate`] per agent, keyed by the `AgentId`'s numeric
/// id (`agent.0`) rather than its display name, and `now_ms` is the run's
/// elapsed clock: `translate` sees one event at a time and has no clock of
/// its own, so mid-reply pacing has to be threaded in from the drain loop the
/// same way `agent_task` is.
///
/// Keying by id — not by `agent_name(...)`'s specialty string — matters
/// because specialty is LLM-authored free text with no uniqueness
/// constraint, and the scheduler runs up to `CONCURRENCY` tasks in
/// parallel: two concurrently-running tasks CAN share a specialty. Keying
/// the gate by name would collapse both agents onto one `TextGate`, so
/// their fragments would interleave into a single buffer and be emitted as
/// one `Delta` — genuine cross-agent text concatenation, not merely shared
/// attribution. Keying by `agent.0` gives every real agent its own buffer,
/// so no two agents' text can ever land in one payload.
///
/// This does NOT fix same-specialty agents being *displayed* as one: the
/// emitted `Delta`'s `agent` field is still `agent_name(...)`, so two
/// concurrent agents sharing a specialty still emit Deltas under the same
/// name and the app still merges them into one card. That is the
/// pre-existing agent-naming conflation — `Activity` and `StatsTick` already
/// name agents by specialty the same way — not something this gate solves
/// or was ever meant to.
pub(super) fn translate(
    ev: &HiveEvent,
    specialties: &HashMap<TaskId, String>,
    agent_task: &mut HashMap<u64, TaskId>,
    gates: &mut HashMap<u64, TextGate>,
    now_ms: u64,
) -> Vec<PluginEvent> {
    let specialist_of = |t: &TaskId| {
        specialties
            .get(t)
            .cloned()
            .unwrap_or_else(|| format!("specialist-{}", t.0))
    };
    let agent_name = |a: &AgentId, agent_task: &HashMap<u64, TaskId>| {
        agent_task
            .get(&a.0)
            .map(specialist_of)
            .unwrap_or_else(|| format!("agent-{}", a.0))
    };
    match ev {
        HiveEvent::AgentSpawned { agent, task } => {
            agent_task.insert(agent.0, *task);
            vec![PluginEvent::Activity {
                agent: specialist_of(task),
                state: "thinking".into(),
                from: "hive".into(),
            }]
        }
        HiveEvent::TaskStateChanged { task, state } => match state {
            TaskState::Done | TaskState::Failed | TaskState::Cancelled => {
                vec![PluginEvent::Activity {
                    agent: specialist_of(task),
                    state: "idle".into(),
                    from: String::new(),
                }]
            }
            _ => vec![],
        },
        HiveEvent::TokenDelta { agent, output, .. } => vec![PluginEvent::StatsTick {
            agent: agent_name(agent, agent_task),
            tokens: u64::from(*output),
        }],
        HiveEvent::CostDelta { .. } => vec![],
        HiveEvent::OutputDelta { agent, text } => {
            if !text_streaming_enabled() {
                return vec![];
            }
            let name = agent_name(agent, agent_task);
            let gate = gates.entry(agent.0).or_insert_with(TextGate::new);
            match gate.push(text, now_ms) {
                // Not a subagent SECTION: a swarm's cards are not marked
                // either (it has its own view), and marking only the live
                // half would fold a card that unfolds when it settles.
                Some(payload) => vec![PluginEvent::Delta {
                    agent: name,
                    text: payload,
                    sub: false,
                }],
                None => vec![],
            }
        }
        // Reasoning rides its own lane of the same gate (see `TextGate`).
        HiveEvent::ThoughtDelta { agent, text } => {
            if !text_streaming_enabled() {
                return vec![];
            }
            let name = agent_name(agent, agent_task);
            let gate = gates.entry(agent.0).or_insert_with(TextGate::new);
            match gate.push_thought(text, now_ms) {
                Some(payload) => vec![PluginEvent::Thought {
                    agent: name,
                    text: payload,
                }],
                None => vec![],
            }
        }
        // The reply flushes the thought the gap still held, FIRST: a
        // `Thought` has no settled twin to heal it, and one that landed after
        // its reply would read as the agent thinking about nothing.
        HiveEvent::OutputChunk { agent, text } => {
            let name = agent_name(agent, agent_task);
            let mut out = Vec::new();
            if let Some(tail) = gates.get_mut(&agent.0).and_then(TextGate::flush_thought) {
                out.push(PluginEvent::Thought {
                    agent: name.clone(),
                    text: tail,
                });
            }
            // A call the worker's answer never ran is smith's row under it
            // (`not_run`), as on the relay, not the worker's last words.
            let (said, not_run) = crew_hive::tools::split_note(text);
            out.push(msg(name.as_str(), said));
            out.extend(not_run.map(|n| msg("agent smith", n)));
            out
        }
        // Tool use is NOT a transcript card any more. The app draws the live
        // tool block (`chattool`) straight from the forwarded `Hive` event:
        // a spinner and the subject while the call runs, `✓`/`✗` and the
        // duration on the result, the output on a click, and the whole block
        // folds to `▸ N tool calls` when the reply settles. Emitting a
        // `[tool]` card here as well showed every call twice (0.21.46–50).
        // The relay engine (`toolcall.rs`) has no hive events, so its cards
        // stay. What this arm still owns is the ACTIVITY: the header counts
        // up either way; only this says the agent is on a tool, and whose
        // wait it is — and the app binds the hive agent id to a name from
        // exactly this `from: "hive"` event.
        HiveEvent::ToolCall { agent, label, .. } => {
            vec![PluginEvent::Activity {
                agent: agent_name(agent, agent_task),
                state: format!("tool {label}"),
                from: "hive".into(),
            }]
        }
        // Back to thinking — bare `tool` clears the label without starting a
        // new hop (see the app's `absorb_activity`). The result itself rides
        // the forwarded `Hive` event, clipped by [`forwarded`].
        HiveEvent::ToolResult { agent, .. } => {
            vec![PluginEvent::Activity {
                agent: agent_name(agent, agent_task),
                state: "tool".into(),
                from: String::new(),
            }]
        }
        // A task failure is chat-visible content, not a connection loss: the
        // app's chat pane treats `PluginEvent::Error` as the broker connection
        // dropping (sets connected=false and discards the text), so surface
        // this as a normal message from the failing agent/task instead.
        HiveEvent::Failed { agent, error } => {
            vec![msg(
                agent_name(agent, agent_task).as_str(),
                format!("{}{error}", crate::broker::turnend::WORKER_FAILED),
            )]
        }
        // Rides the forwarded `Hive` event alone: the pane draws it as a
        // line in the tool block, and it is nobody's activity — no agent is
        // waiting on a skill the way it waits on a tool.
        HiveEvent::Loaded { .. } | HiveEvent::ToolBudget { .. } => vec![],
    }
}

/// The copy of a hive event that crosses the wire as `PluginEvent::Hive`,
/// or `None` for one that must not.
///
/// `OutputDelta` (and `ThoughtDelta`) fires once per SSE fragment (see
/// `ApiAgent`), so forwarding it raw would flood the wire with exactly what
/// `TextGate` (tick.rs) exists to coalesce — and the app ignores raw
/// `Hive{OutputDelta}` outright. Only the coalesced `Delta`/`Thought` that
/// [`translate`] derives from it may cross.
///
/// A `ToolResult` carries the tool's whole output, and a `curl` of a large
/// page has no ceiling of its own; the transcript used to bound it when the
/// result was a card, so the bound moves here now that the live block reads
/// the event directly. `toolclip`, not `route::clip`: the latter flattens
/// whitespace, which would fold every line of output onto the block's
/// preview line.
pub(super) fn forwarded(ev: &HiveEvent) -> Option<HiveEvent> {
    match ev {
        HiveEvent::OutputDelta { .. } | HiveEvent::ThoughtDelta { .. } => None,
        HiveEvent::ToolResult {
            agent,
            label,
            ok,
            text,
            ms,
        } => Some(HiveEvent::ToolResult {
            agent: agent.clone(),
            label: label.clone(),
            ok: *ok,
            text: crate::broker::toolclip::clip_result(text.trim_end(), RESULT_CLIP),
            ms: *ms,
        }),
        other => Some(other.clone()),
    }
}

#[cfg(test)]
#[path = "swarmmsg_tests.rs"]
mod tests;
