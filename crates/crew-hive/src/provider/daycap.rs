//! OpenRouter's free allowance for the day, spent.
//!
//! WHY: its `:free` models share one allowance per account per UTC day, and
//! past it every one of them answers the same 429 until the day turns. Read
//! as a busy minute, that was retried twice on each free model of the chain,
//! seconds apart, and the person was told to wait a minute: 27 s to an answer
//! the first refusal already held (measured 2026-12-30). One reading for all
//! who ask: the retry, the swarm's second run, the walk down the chain and
//! the hint.
//!
//! Only OpenRouter's refusal is read, captured live the same day. Gemini,
//! OpenAI and Groq have daily limits too, but none of their pages shows the
//! body, and a guess here would stop a retry that works.
use serde_json::Value;

/// Whether `body` is the refusal of a spent free day. Only the error's own
/// source and sentence count: `metadata.previous_errors` lists what OTHER
/// models said on the way to an error that may well pass.
pub(super) fn spent(body: &str) -> bool {
    refusal(body).is_some()
}

/// When the day turns, as `00:00 UTC`; `None` when the refusal does not say.
pub(super) fn ends(body: &str) -> Option<String> {
    let e = refusal(body)?;
    let at = &e["metadata"]["headers"]["X-RateLimit-Reset"];
    let ms = at.as_u64().or_else(|| at.as_str()?.parse().ok())?;
    let min = ms / 60_000 % (24 * 60);
    Some(format!("{:02}:{:02} UTC", min / 60, min % 60))
}

/// Whether `model` draws on that allowance: a `:free` variant, or the router
/// that picks among them. A paid model on the same key still answers.
pub(super) fn draws_on(model: &str) -> bool {
    model.ends_with(":free") || model == "openrouter/free"
}

fn refusal(body: &str) -> Option<Value> {
    let v: Value = serde_json::from_str(body).ok()?;
    let e = v.get("error")?;
    let is = e["metadata"]["limit_source"] == "openrouter_free_tier_daily"
        || e["message"]
            .as_str()
            .is_some_and(|m| m.contains("free-models-per-day"));
    is.then(|| e.clone())
}

#[cfg(test)]
#[path = "daycap_tests.rs"]
mod tests;
