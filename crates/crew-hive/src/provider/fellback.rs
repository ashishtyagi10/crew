//! The walk down a model chain, and what it skipped on the way.
//!
//! WHY: an OpenAI-compatible provider tries its chain in order
//! (`CREW_DASHSCOPE_MODEL="qwen-max,qwen-flash"`) and moved on at any
//! failure without a word, so a first model that 404ed on every call was
//! never heard of again while another one answered, at its own price and
//! its own quality. The reply that finally answers now carries what was
//! skipped and why ([`Completion::fell_back`]). It is recorded HERE, where
//! the chain moves on: a response's own `model` cannot tell a fallback from
//! a router answering with a snapshot id the slug does not spell (`served`).
use super::{cutrung, extract_message, one_line, Completion, ProviderError};

/// How much of one skipped model's reason is kept: enough for a provider's
/// one-sentence diagnosis, short of its whole envelope.
const WHY_MAX: usize = 80;

/// The ordered, de-duplicated models to try for one request: the requested model
/// first, then each configured fallback not already present. Because free
/// OpenRouter models route to *different* upstream providers, a different slug
/// often dodges a provider-specific throttle even when the account-wide daily
/// cap is shared.
pub(super) fn attempt_chain(primary: &str, fallbacks: &[String]) -> Vec<String> {
    let mut chain = vec![primary.to_string()];
    for m in fallbacks {
        if !m.is_empty() && !chain.contains(m) {
            chain.push(m.clone());
        }
    }
    chain
}

/// A comma-separated model chain (`CREW_*_MODEL="a, b"`) as an ordered
/// list, `default` when unset or blank. One parser for every chain knob, so
/// the broker and the swarm read the same variable the same way.
pub fn parse_model_chain(env_val: Option<String>, default: Vec<String>) -> Vec<String> {
    let parsed: Vec<String> = env_val
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if parsed.is_empty() {
        default
    } else {
        parsed
    }
}

/// One request's walk down its chain: each model that failed, as
/// `model: why`, and the last error, which is the answer when none answers
/// and none was cut short of one (`cuts`).
#[derive(Default)]
pub(super) struct Walk {
    skipped: Vec<String>,
    last: Option<ProviderError>,
    /// The replies cut before a word (`cutrung`). When no model answers, the
    /// first of them is the reply, not an error: it is what the request came
    /// back with before the chain looked further.
    cuts: Vec<Completion>,
    /// The free day is spent (`daycap`): no other free model will answer.
    no_free: bool,
}

impl Walk {
    /// The next model worth asking: once the free day is spent, the rest of
    /// the free ones are passed over and a paid one is still asked.
    pub(super) fn next(&self, chain: &mut impl Iterator<Item = String>) -> Option<String> {
        chain.find(|m| !(self.no_free && super::daycap::draws_on(m)))
    }

    /// `model` failed with `e`; the chain moves on.
    pub(super) fn failed(&mut self, model: &str, e: ProviderError) {
        self.skipped.push(format!("{model}: {}", why(&e)));
        let day = matches!(&e, ProviderError::Api(b) if super::daycap::spent(b));
        self.no_free |= day;
        // With the free day spent, the error to report is the one that says
        // what helps: a paid model that is only busy (worth another run),
        // else the day and when it turns, else whatever came last.
        let kept = |l: &ProviderError| !day || l.is_transient();
        if self.no_free && !e.is_transient() && self.last.as_ref().is_some_and(kept) {
            return;
        }
        self.last = Some(e);
    }

    /// What `model` came back with: how the walk ends, or `None` when the
    /// next model is to be asked.
    pub(super) fn took(
        &mut self,
        model: &str,
        got: Result<Completion, ProviderError>,
    ) -> Option<Result<Completion, ProviderError>> {
        match got {
            Ok(c) if cutrung::is(&c) => self.cut(model, c),
            Ok(c) if !self.cuts.is_empty() && cutrung::blank(&c) => self.cut(model, c),
            Ok(c) => return Some(std::mem::take(self).answered(model, c)),
            Err(e) if account_wide(&e) => return Some(std::mem::take(self).stopped(e)),
            Err(e) => self.failed(model, e),
        }
        None
    }

    /// `model` replied `c`, with nothing in it; the chain moves on.
    fn cut(&mut self, model: &str, c: Completion) {
        let mut c = c.served_by(model);
        c.fell_back = self.skipped.join("; ");
        self.skipped.push(format!("{model}: {}", cutrung::why(&c)));
        self.cuts.push(c);
    }

    /// `c`, answered by `model` and billed at it rather than at the model
    /// asked for first (`Completion::model`), saying what was skipped.
    pub(super) fn answered(self, model: &str, c: Completion) -> Result<Completion, ProviderError> {
        let mut c = cutrung::with_spent(c.served_by(model), &self.cuts);
        c.fell_back = self.skipped.join("; ");
        Ok(c)
    }

    /// No model answered: the last one's error says why (but see [`Self::failed`]
    /// and [`Self::stopped`]).
    pub(super) fn exhausted(mut self) -> Result<Completion, ProviderError> {
        let none = || ProviderError::Api("no model attempted".into());
        let e = self.last.take().unwrap_or_else(none);
        self.stopped(e)
    }

    /// `e` ended the walk: the request's error, unless a cut reply is held.
    pub(super) fn stopped(mut self, e: ProviderError) -> Result<Completion, ProviderError> {
        if self.cuts.is_empty() {
            return Err(e);
        }
        let first = self.cuts.remove(0);
        Ok(cutrung::with_spent(first, &self.cuts))
    }
}

/// Whether `e` belongs to the ACCOUNT rather than to the model: no other rung on the same key
/// can answer it, so the walk stops instead of asking each in turn and reporting the last.
///
/// A missing or refused key always is. Of the money errors only those that name the account
/// are: OpenAI's `insufficient_quota` (billing), DeepSeek's insufficient balance, DashScope's
/// `Arrearage`. Not OpenRouter's "insufficient credits" — a `:free` rung still answers it —
/// nor a plain "quota", which DashScope and Gemini keep per model.
pub(super) fn account_wide(e: &ProviderError) -> bool {
    let (msg, body) = match e {
        ProviderError::MissingKey(_) => return true,
        ProviderError::Api(body) => (extract_message(body).unwrap_or_default(), body.as_str()),
        ProviderError::Status(s) => (s.clone(), ""),
        _ => return false,
    };
    if super::hint::is_key(&msg, body) {
        return true;
    }
    let hay = super::hint::hay(&msg, body);
    [
        "insufficient_quota",
        "insufficient balance",
        "insufficient_balance",
        "arrearage",
    ]
    .iter()
    .any(|f| hay.contains(f))
}

/// A failure in a few words: the provider's own sentence, without the JSON
/// envelope it came in or the advice `api_message` adds for a person who can
/// act on it — the chain already did — else the error as it reads.
pub(super) fn why(e: &ProviderError) -> String {
    let said = match e {
        ProviderError::Api(body) => extract_message(body).unwrap_or_else(|| one_line(body)),
        ProviderError::Status(s) | ProviderError::Http(s) => one_line(s),
        other => one_line(&other.to_string()),
    };
    match said.char_indices().nth(WHY_MAX) {
        Some((cut, _)) => format!("{}\u{2026}", said[..cut].trim_end()),
        None => said,
    }
}

#[cfg(test)]
#[path = "fellback_tests.rs"]
mod tests;
