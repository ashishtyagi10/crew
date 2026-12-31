//! A model of the chain that hit the token ceiling before it said a word.
//!
//! WHY: a model that thinks can spend its whole reply on it. The host calls
//! that a success, so the chain stopped there, and the turn's answer was a
//! bare "cut off at the token limit" while the next model stood idle. The
//! same request to the same model is cut at the same place (`resume` never
//! asks it again), but another model may think less, or not at all.
//!
//! The reply was billed all the same, so what it used is added to the reply
//! that ends the walk.
use super::Completion;

/// Cut at the ceiling with nothing said and no tool called.
pub(super) fn is(c: &Completion) -> bool {
    c.truncated && blank(c)
}

/// Nothing said and no tool called, whatever ended it. Alone it is asked for
/// again (`resume`), but BELOW a cut reply that would run, and bill, the cut
/// model once more for each try: there it is one more model with no answer.
pub(super) fn blank(c: &Completion) -> bool {
    c.text.trim().is_empty() && c.calls.is_empty()
}

/// `c` in the few words the chain's "fell back to" line has for it.
pub(super) fn why(c: &Completion) -> String {
    if !c.truncated {
        return "an empty reply".into();
    }
    format!(
        "cut off at the token limit before a word ({} tokens)",
        c.output_tokens
    )
}

/// `c` with what the `cuts` before it used. The tokens are summed as
/// `cutoff` sums a continued reply's (and over-read the context by those
/// prompts, as there); the cost is summed at each model's OWN price, since
/// one total priced at the model that answered could be far off. When one of
/// them has no price, `c` keeps the cost it came with: a host's own figure
/// (the cut replies then go uncounted), or none, and whoever bills the reply
/// prices all the tokens.
pub(super) fn with_spent(mut c: Completion, cuts: &[Completion]) -> Completion {
    if cuts.is_empty() {
        return c;
    }
    let own = |c: &Completion| match c.cost_microusd {
        0 => crate::pricing::estimate(&c.model, c),
        said => Some(said),
    };
    let cost: Option<u64> = cuts.iter().chain([&c]).map(own).sum();
    for cut in cuts {
        c.input_tokens = c.input_tokens.saturating_add(cut.input_tokens);
        c.cached_input_tokens = c
            .cached_input_tokens
            .saturating_add(cut.cached_input_tokens);
        c.cache_write_tokens = c.cache_write_tokens.saturating_add(cut.cache_write_tokens);
        c.output_tokens = c.output_tokens.saturating_add(cut.output_tokens);
    }
    c.cost_microusd = cost.unwrap_or(c.cost_microusd);
    c
}

#[cfg(test)]
#[path = "cutrung_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "cutrungbill_tests.rs"]
mod bill_tests;
