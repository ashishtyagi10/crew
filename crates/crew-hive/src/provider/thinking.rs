//! Asking an OpenAI-compatible endpoint to SHOW its reasoning.
//!
//! Every host parses whatever reasoning comes back (`openai_http`); only two
//! need asking. DashScope's Qwen3 hides its thinking unless a streamed
//! request carries `enable_thinking: true`, so the opt-in rides the
//! streaming body alone. A request that does NOT stream is told
//! `enable_thinking: false`: those are one-shot calls (the reply judge, the
//! router, the `?` command suggestion, commit messages, the planner), and qwen3.8-max now thinks
//! on them by default, unbounded and unseen (measured 2026-10-22, a
//! judge-sized prompt: 211–292 reasoning tokens and 7.3–9.5 s, against 1.4–
//! 1.6 s told not to; the judge's 30 s timeout fired on 2 of 5 runs).
//! OpenRouter's unified field is `reasoning: {enabled: …}`, which it
//! translates for whichever upstream serves the slug; a one-shot whose whole
//! reply is no bigger than the thinking budget (a route, a verdict, a pick:
//! 128–384 tokens) is told `false`. It used to be told `true`: the free head
//! model spent a router call's 128 tokens thinking and answered nothing,
//! every time, and leaving the field out did the same (measured 2026-12-28;
//! told no, it answers). A review or a plan has the room, and still thinks.
//! Anything else (NVIDIA NIM, a local
//! vLLM, the DIRECT rows) gets no extra field: an unknown key is a 400 on
//! some of them, and their models reason in the open already.
//!
//! `CREW_THINKING=0` turns the opt-in off, in the style of `CREW_STREAM_TEXT`
//! (the broker's text-streaming switch): a run that regresses on a provider's
//! reasoning field has one knob to turn, and a test one value to pass.

/// Whether requests may opt into reasoning at all. Default on; only an
/// explicit `0` turns it off.
pub(crate) fn thinking_enabled() -> bool {
    enabled_from(std::env::var("CREW_THINKING").ok().as_deref())
}

/// [`thinking_enabled`]'s decision, with the value passed in — the testable
/// half, in the manner of `AnthropicProvider::from_key`.
pub(crate) fn enabled_from(var: Option<&str>) -> bool {
    !matches!(var, Some("0"))
}

/// Reasoning tokens a request may spend before it answers: `CREW_THINKING_BUDGET`,
/// default [`BUDGET`].
///
/// Measured (2026-09-27, DashScope): with thinking opted in and NO bound,
/// qwen3-max reasoned for 107 s — 16,800 characters — before its first tool
/// call on a one-line question, and even "is 9.11 larger than 9.9?" took
/// 16 s. The pane shows the thinking live, but a thought that outlasts the
/// patience of the person watching it is a hang with scenery. 512 tokens is
/// ~15 s at the ~30 tok/s qwen3-max reasons at.
pub(crate) fn budget() -> u32 {
    std::env::var("CREW_THINKING_BUDGET")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .filter(|n| *n > 0)
        .unwrap_or(BUDGET)
}

/// See [`budget`].
pub(crate) const BUDGET: u32 = 512;

/// The body fields this endpoint needs to show its reasoning — and to bound
/// it — for a request that streams (`streaming`) or does not, with `room`
/// tokens for its reply. Empty when the endpoint needs none.
pub(crate) fn opt_in(
    endpoint: &str,
    streaming: bool,
    room: u32,
) -> Vec<(&'static str, serde_json::Value)> {
    opt_in_if(thinking_enabled(), endpoint, streaming, room, budget())
}

/// [`opt_in`] with the switch and the budget handed in rather than read from
/// the environment.
pub(crate) fn opt_in_if(
    enabled: bool,
    endpoint: &str,
    streaming: bool,
    room: u32,
    budget: u32,
) -> Vec<(&'static str, serde_json::Value)> {
    // A one-shot call says no to thinking whatever the switch:
    // `CREW_THINKING=0` is a request for less reasoning, never more. A model
    // that only thinks refuses the no with a 400, and is asked again without.
    if endpoint.contains("dashscope") && !streaming {
        return vec![("enable_thinking", serde_json::json!(false))];
    }
    // Never under [`BUDGET`]: a budget turned down to 300 would leave a judge
    // 84 tokens to answer in. At 1024 the model keeps to its 512 and answers.
    if endpoint.contains("openrouter.ai") && !streaming && room <= budget.max(BUDGET) {
        return vec![("reasoning", serde_json::json!({"enabled": false}))];
    }
    if !enabled {
        return Vec::new();
    }
    if endpoint.contains("dashscope") {
        return vec![
            ("enable_thinking", serde_json::json!(true)),
            ("thinking_budget", serde_json::json!(budget)),
        ];
    }
    if endpoint.contains("openrouter.ai") {
        return vec![(
            "reasoning",
            serde_json::json!({"enabled": true, "max_tokens": budget}),
        )];
    }
    Vec::new()
}

/// Remove any reasoning opt-in from `body`, for the one retry after a 400.
/// `true` when there was one to remove — a body that never asked has nothing
/// to retry without.
pub(crate) fn strip(body: &mut serde_json::Value) -> bool {
    let Some(obj) = body.as_object_mut() else {
        return false;
    };
    let had = obj.remove("enable_thinking").is_some();
    obj.remove("thinking_budget");
    obj.remove("reasoning").is_some() || had
}

#[cfg(test)]
#[path = "thinking_tests.rs"]
mod tests;
