//! The router's own call, and the one reply of it that is no reply.
//!
//! WHY: a model that thinks can spend the grammar's 128 tokens on it and say
//! nothing. That read as an off-grammar reply, so the same models were asked
//! once more, cut again, and the line blamed the grammar. The chain has
//! already asked every model it has (`crew_hive`'s `cutrung`); asking the
//! lot again only doubles the wait.
use crew_hive::provider::cutoff::CUT_OFF;
use crew_hive::{Completion, Spent};

use super::classify::{live_reply, CLASSIFY_TIMEOUT, INTENT_MAX_TOKENS};
use super::decision::Routing;

/// The router's own call: the grammar's output ceiling on the cheap tier,
/// under [`CLASSIFY_TIMEOUT`]. `pub(super)` so the tighter bound stays the
/// router's — nothing outside `intent` can pick it up by accident. Its cost
/// comes back with the reply: the router is a call of the turn it routes,
/// and the turn's total must count it (`turnspent`).
pub(super) fn live_router() -> Option<impl Fn(&str) -> Result<(String, Spent), String>> {
    let call = live_reply(
        INTENT_MAX_TOKENS,
        crew_hive::ModelTier::Cheap,
        CLASSIFY_TIMEOUT,
        false,
    )?;
    Some(move |p: &str| call(p).map(|(c, spent)| (said(c), spent)))
}

/// The reply's text, or [`CUT_OFF`] when the ceiling cut it before a word.
/// One cut after its first line still names a shape, and is left as it is.
fn said(c: Completion) -> String {
    match c.truncated && c.text.trim().is_empty() {
        true => CUT_OFF.to_string(),
        false => c.text,
    }
}

/// Where a reply that [`said`] nothing leaves the message, else `None`.
pub(super) fn unsaid(reply: &str) -> Option<Routing> {
    (reply == CUT_OFF)
        .then(|| Routing::Failed("the model hit its token limit before a word".into()))
}

#[cfg(test)]
#[path = "router_tests.rs"]
mod tests;
