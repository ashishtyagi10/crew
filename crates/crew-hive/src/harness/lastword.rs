//! The last word: one more model call, with the tools taken away, for a
//! worker the budget stopped while it was still asking for them.
//!
//! A worker that spent its rounds reading and asked for one more read used to
//! end on whatever it had written beside that last ask, usually nothing, plus
//! the budget note. Everything it had gathered was in the prompt for a round
//! that never went out, and the swarm's closing answer and its judge were
//! handed an empty task. So that prompt goes out once more, with no tools on
//! it and one instruction at the end: answer now.
//!
//! The batch the budget stopped is RUN first, and the last word reads it.
//! The swarm refused it and the relay ran it unread; the relay was right that
//! it should run (22 of 22 of its budget stops asked for one, live
//! 2026-10-23: the batch is the edits and the check that prove the answer),
//! and the swarm right that something should read it.
//!
//! Both loops send it as ONE plain prompt: the task, every exchange so far,
//! the instruction. The native loop's turns are written out as text rather
//! than resent as turns, because a request that carries tool_use and
//! tool_result blocks with no tools beside it is one Anthropic refuses, and a
//! refused last word is a failed turn (`end`).

#[cfg(test)]
#[path = "cutunsaid_tests.rs"]
mod cut_tests;
#[cfg(test)]
#[path = "lastwordkit_tests.rs"]
mod kit;
#[cfg(test)]
#[path = "lastwordrun_tests.rs"]
mod run_tests;
#[cfg(test)]
#[path = "lastword_tests.rs"]
mod tests;

use std::sync::Arc;

use super::chunks::ChunkSink;
use super::{Ended, TurnContext};
use crate::graph::ModelTier;
use crate::provider::{cutoff, CompletionRequest, Provider, ToolInvocation, Turn};
use crate::tools::{exchanges::Exchange, Tools};

/// What the last word's prompt ends on.
pub(super) const INSTRUCTION: &str = "Your tool budget is spent. Answer the task now from \
     what you have gathered; say plainly what you could not check.";

/// How the reason of a turn with no last word opens; the scheduler knows it by this
/// (`sched::replan::worth_it`).
pub(crate) const SPENT: &str = "tool budget spent (";

/// The whole request text. `body` is the task WITHOUT a tools section: a
/// syntax the model can no longer use is an invitation to use it anyway.
/// `list` is the task's checklist section, above the exchanges as in every
/// follow-up, so the answer can say which steps it did not reach.
/// `ending` is the engine's line on how an answer ends (`TurnSpec::ending`).
pub(super) fn prompt(body: &str, list: &str, done: &str, ending: &str) -> String {
    let instruction = match super::toolloop::ended(ending) {
        and if and.is_empty() => INSTRUCTION.to_string(),
        and => format!("{}{and}.", INSTRUCTION.trim_end_matches('.')),
    };
    format!("{body}\n\n{list}TOOL EXCHANGES SO FAR:\n{done}\n\n{instruction}")
}

/// The native loop's turns as the text loop writes its exchanges, every
/// result whole: the native loop resends every turn whole, so that is what
/// its next round would have carried.
pub(super) fn transcript(turns: &[Turn], label: impl Fn(&ToolInvocation) -> String) -> String {
    let mut shown = Vec::new();
    let mut asked: Option<(&str, &[ToolInvocation])> = None;
    for turn in turns {
        match turn {
            Turn::Assistant { text, calls } => asked = Some((text, calls)),
            Turn::ToolResults(results) => {
                let Some((said, calls)) = asked.take() else {
                    continue;
                };
                // The loop answers every call, in order, so the two zip.
                let rounds = calls.iter().zip(results).map(|(c, r)| {
                    (
                        label(c),
                        c.input.to_string(),
                        super::reminder::strip(&r.content).to_string(),
                    )
                });
                shown.push(written(said, rounds));
            }
            Turn::User(_) => {}
        }
    }
    shown.join("\n\n")
}

/// `(label, args, result)` exchanges, whole, the first under `said`.
fn written(said: &str, rounds: impl Iterator<Item = (String, String, String)>) -> String {
    let shown: Vec<String> = rounds
        .enumerate()
        .map(|(i, (label, args, result))| {
            let said = if i == 0 { said } else { "" };
            Exchange::new(said, &label, &args, result).to_string()
        })
        .collect();
    shown.join("\n\n")
}

/// The turn's end once its budget is spent: `req`, the last word's request, sent once with no
/// tools, and its answer under the budget note.
///
/// A last word that failed or said nothing ends the turn as any failed call does. It used to be
/// dropped, and the turn answered with what stood above its last calls and the same note a good
/// last word gets: "Now let me run the tests:" was a finished turn to the receipt, to
/// `crew exec`, and to the swarm's closing answer.
pub(super) async fn end(
    ctx: &TurnContext,
    provider: &Arc<dyn Provider>,
    req: CompletionRequest,
    tier: ModelTier,
    tools: &Arc<dyn Tools>,
    sink: &ChunkSink,
) -> Ended {
    let said = ask(ctx, provider, req, tier, sink).await;
    if ctx.stopped() {
        return Ended::Stopped;
    }
    let rounds = ctx.budget.total();
    match said {
        Ok(answer) => {
            let text = super::toolloop::with_budget_note(&answer, rounds);
            super::finish::answer(ctx, Some(tools), text)
        }
        Err(none) => {
            let s = if rounds == 1 { "" } else { "s" };
            let why = format!("{SPENT}{rounds} round{s}), then {}", none.why);
            // Run again on an empty pool, the task would start over with no tools to do it with.
            super::failure::ended(ctx, why, none.passes && ctx.budget.left() > 0)
        }
    }
}

/// Why a last word that is only one more call is none.
const ONE_MORE: &str = "a call for one more tool, and no answer";

/// Why there is no last word, and whether that passes (`ProviderError::is_transient`).
struct Unsaid {
    why: String,
    passes: bool,
}

/// The last word, billed like any other round (`tier` when its model has no price of its own).
/// The tool directives it ends on are cut: nothing is left to run them, and left in the output
/// they are imitated by the next agent to read it. A reply that was nothing else is no answer.
async fn ask(
    ctx: &TurnContext,
    provider: &Arc<dyn Provider>,
    req: CompletionRequest,
    tier: ModelTier,
    sink: &ChunkSink,
) -> Result<String, Unsaid> {
    let unsaid = |why: &str| Unsaid {
        why: why.into(),
        passes: false,
    };
    // `end` looks at the stop itself: what is said of one here is not read.
    if ctx.stopped() {
        return Err(unsaid("a stop"));
    }
    let model = req.model.clone();
    let call = provider.complete_streaming(req, Arc::clone(&sink.on_chunk));
    let completion = match ctx.unless_stopped(call).await {
        None => return Err(unsaid("a stop")),
        Some(Err(e)) => {
            return Err(Unsaid {
                why: e.to_string(),
                passes: e.is_transient(),
            })
        }
        Some(Ok(c)) => c,
    };
    sink.settle(&completion);
    super::cost::publish(ctx, &model, tier, &completion);
    if completion.truncated && cutoff::unsaid(&completion.text) {
        return Err(unsaid(cutoff::UNSAID));
    }
    let none_said = completion.text.trim().is_empty();
    match crate::tools::split_tool_calls(&completion.text) {
        // Offered none, a model can still send a structured call.
        None if none_said && !completion.calls.is_empty() => Err(unsaid(ONE_MORE)),
        Some((body, _)) if body.trim().is_empty() => Err(unsaid(ONE_MORE)),
        Some((body, _)) => Ok(body.trim().to_string()),
        None if none_said => Err(unsaid("an empty reply")),
        None => Ok(completion.text.trim().to_string()),
    }
}
