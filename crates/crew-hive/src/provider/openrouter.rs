//! An OpenAI-compatible chat-completions [`Provider`]. Defaults to OpenRouter
//! (`OPENROUTER_API_KEY`), and — because the wire shape is shared — also backs
//! any other OpenAI-compatible endpoint via [`OpenRouterProvider::with_endpoint`]
//! (e.g. Alibaba Cloud DashScope). Mirrors [`super::AnthropicProvider`] but
//! speaks the OpenAI request/response shape (a `messages` array,
//! `choices[].message`).
use std::future::Future;
use std::pin::Pin;

use super::fellback::{account_wide, attempt_chain, Walk};
use super::openai_http::{request_with_retry, request_with_retry_streaming};
use super::thinking;
use super::{
    request_timeout, ChunkFn, Completion, CompletionRequest, Provider, ProviderError, Turn,
};

const ENDPOINT: &str = "https://openrouter.ai/api/v1/chat/completions";

/// Cheap to clone (the `reqwest::Client` is an `Arc` internally; the key is a
/// short `String`).
#[derive(Clone)]
pub struct OpenRouterProvider {
    client: reqwest::Client,
    api_key: String,
    /// The chat-completions URL — OpenRouter by default, any OpenAI-compatible
    /// endpoint via [`Self::with_endpoint`].
    endpoint: String,
    /// Fallback model chain: when the requested model is rate-limited or
    /// unavailable, `complete` advances to the next slug here, and the reply
    /// says what it skipped (`fellback`). Empty = no fallback (just the
    /// request's own model, with transient retry).
    fallbacks: Vec<String>,
}

/// The `messages` array shared by [`Provider::complete`] and
/// [`Provider::complete_streaming`]: an optional system prompt, the user
/// prompt, then every turn since.
///
/// The assistant's `tool_calls` are replayed in the history, and each result
/// goes back as its own `role: "tool"` message keyed by `tool_call_id` — the
/// OpenAI shape pairs them by that id, so one message per result, never one
/// message carrying several.
fn build_messages(req: &CompletionRequest) -> Vec<serde_json::Value> {
    let req = &*super::imagecap::capped(req);
    let mut messages = Vec::new();
    if let Some(sys) = &req.system {
        messages.push(serde_json::json!({"role": "system", "content": sys}));
    }
    let first = super::openrouterimage::user_content(&req.model, &req.prompt, &req.images);
    messages.push(serde_json::json!({"role": "user", "content": first}));
    for turn in &req.turns {
        match turn {
            Turn::Assistant { text, calls } => {
                let mut m = serde_json::json!({"role": "assistant"});
                // `content` must be present even when empty; null is what the
                // API itself sends for a tool-only reply and what it expects
                // back.
                m["content"] = if text.is_empty() {
                    serde_json::Value::Null
                } else {
                    serde_json::json!(text)
                };
                if !calls.is_empty() {
                    m["tool_calls"] = calls
                        .iter()
                        .map(|c| {
                            serde_json::json!({
                                "id": c.id,
                                "type": "function",
                                "function": {
                                    "name": c.name,
                                    // Back to a STRING: the shape sends
                                    // arguments serialised in both directions.
                                    "arguments": c.input.to_string(),
                                },
                            })
                        })
                        .collect();
                }
                messages.push(m);
            }
            Turn::ToolResults(results) => {
                for r in results {
                    // No `is_error` flag exists here, so a failure has to say
                    // so in the content or the model reads it as data.
                    let content = if r.is_error {
                        format!("ERROR: {}", r.content)
                    } else {
                        r.content.clone()
                    };
                    let content =
                        super::openrouterimage::tool_text(&req.model, &content, &r.images);
                    messages.push(serde_json::json!({
                        "role": "tool",
                        "tool_call_id": r.id,
                        "content": content,
                    }));
                }
                messages.extend(super::openrouterimage::follow_up(&req.model, results));
            }
            Turn::User(text) => {
                messages.push(serde_json::json!({"role": "user", "content": text}));
            }
        }
    }
    messages
}

/// The `tools` array in the OpenAI shape, or `None` when there are none.
fn build_tools(req: &CompletionRequest) -> Option<serde_json::Value> {
    (!req.tools.is_empty()).then(|| {
        req.tools
            .iter()
            .map(|t| {
                serde_json::json!({
                    "type": "function",
                    "function": {
                        "name": t.name,
                        "description": t.description,
                        "parameters": t.input_schema,
                    },
                })
            })
            .collect()
    })
}

/// OpenRouter reports exact request cost when asked. Other OpenAI-compatible
/// endpoints (DashScope!) may 400 on the unknown `usage` field, so the ask is
/// gated on the real openrouter.ai endpoint.
fn wants_cost(endpoint: &str) -> bool {
    endpoint.contains("openrouter.ai")
}

/// One model attempt's base request body (before `stream`/`stream_options`
/// are layered on for the streaming path — see `request_with_retry_streaming`).
/// `think` is the endpoint's reasoning opt-in, if it has one
/// (`thinking::opt_in`) — passed in, not looked up, so the body is a pure
/// function of its arguments.
fn build_body(
    model: &str,
    req: &CompletionRequest,
    messages: &[serde_json::Value],
    report_cost: bool,
    think: Vec<(&'static str, serde_json::Value)>,
) -> serde_json::Value {
    // A picture is given to the model that answers, not the one first asked:
    // a fallback is rendered afresh (`openrouterimage::carries`).
    let rebuilt;
    let messages = match model != req.model && super::openrouterimage::carries(req) {
        true => {
            let asked = CompletionRequest {
                model: model.to_string(),
                ..req.clone()
            };
            rebuilt = build_messages(&asked);
            &rebuilt[..]
        }
        false => messages,
    };
    let mut body = serde_json::json!({
        "model": model,
        "max_tokens": req.max_tokens,
        "messages": messages,
    });
    if report_cost {
        body["usage"] = serde_json::json!({"include": true});
    }
    if let Some(tools) = build_tools(req) {
        body["tools"] = tools;
    }
    if let Some(e) = super::effort::openai_field(model, req.effort, !req.tools.is_empty()) {
        body["reasoning_effort"] = serde_json::json!(e);
    }
    for (key, value) in think {
        body[key] = value;
    }
    body
}

impl OpenRouterProvider {
    pub fn new(api_key: String) -> Self {
        Self {
            client: super::io::client(request_timeout()),
            api_key,
            endpoint: ENDPOINT.to_string(),
            fallbacks: Vec::new(),
        }
    }

    /// Point the provider at a different OpenAI-compatible chat-completions
    /// URL (e.g. DashScope's compatible mode).
    pub fn with_endpoint(mut self, url: impl Into<String>) -> Self {
        self.endpoint = url.into();
        self
    }

    /// Replace the per-attempt HTTP timeout (default: [`request_timeout`]).
    pub fn with_timeout(mut self, timeout: std::time::Duration) -> Self {
        self.client = super::io::client(timeout);
        self
    }

    /// Set the fallback model chain (see [`OpenRouterProvider::fallbacks`]). The
    /// request's own model is always tried first; these are the alternates.
    pub fn with_fallbacks(mut self, models: Vec<String>) -> Self {
        self.fallbacks = models;
        self
    }

    pub fn from_env() -> Result<Self, ProviderError> {
        Self::from_key(std::env::var("OPENROUTER_API_KEY").ok())
    }

    /// [`Self::from_env`]'s decision, with the value passed in — see
    /// `AnthropicProvider::from_key` for why this is not read from the
    /// environment at test time.
    pub fn from_key(key: Option<String>) -> Result<Self, ProviderError> {
        match key {
            Some(k) if !k.is_empty() => Ok(Self::new(k)),
            _ => Err(ProviderError::MissingKey("OPENROUTER_API_KEY")),
        }
    }
}

impl Provider for OpenRouterProvider {
    fn supports_tools(&self) -> bool {
        true
    }

    /// The endpoint every call posts to, on the client every call uses — so
    /// the socket this opens is the one the next call reuses.
    fn warm(&self) {
        super::warm::warm(&self.client, &self.endpoint);
    }

    fn complete(
        &self,
        req: CompletionRequest,
    ) -> Pin<Box<dyn Future<Output = Result<Completion, ProviderError>> + Send>> {
        let client = self.client.clone();
        let key = self.api_key.clone();
        let endpoint = self.endpoint.clone();
        let mut chain = attempt_chain(&req.model, &self.fallbacks).into_iter();
        let report_cost = wants_cost(&endpoint);
        // On the provider runtime, where the pooled connection lives (`io`).
        super::io::run(async move {
            let messages = build_messages(&req);
            // Try each model in turn; a model that stays rate-limited or is
            // unavailable (retired free slug, upstream error) hands off to the
            // next. A failure of the ACCOUNT — a missing or refused key, an
            // unpaid one — short-circuits: no model on the same key can fix it.
            let mut walk = Walk::default();
            while let Some(model) = walk.next(&mut chain) {
                let think = thinking::opt_in(&endpoint, false, req.max_tokens);
                let body = super::tokencap::for_endpoint(
                    &endpoint,
                    build_body(&model, &req, &messages, report_cost, think),
                );
                match request_with_retry(&client, &endpoint, &key, &body).await {
                    Ok(c) => return walk.answered(&model, c),
                    Err(e) if account_wide(&e) => return Err(e),
                    Err(e) => walk.failed(&model, e),
                }
            }
            walk.exhausted()
        })
    }

    /// Streamed variant of [`Self::complete`]: same model fallback chain,
    /// but only *before* any content has reached the caller. Once a model's
    /// attempt starts forwarding real text through `on_chunk` (tracked via
    /// `started`, set the moment the first visible delta is forwarded —
    /// see [`request_with_retry_streaming`]), a later failure on that same
    /// attempt is returned immediately rather than silently falling through
    /// to the next model: the caller has already shown the user partial
    /// content, and resuming from a different model would splice in
    /// unrelated text under the same reply.
    ///
    /// Tool requests stream too: `consume_sse` reassembles the index-keyed
    /// `tool_calls` fragments (`ssecalls`) into the same `calls` the
    /// non-streamed parse yields. A server that does not stream them at all
    /// ends the stream with neither text nor a call, which would read as the
    /// model declining to use a tool rather than as a decoding gap — so THAT
    /// result, and only that, is re-asked once without streaming.
    fn complete_streaming(
        &self,
        req: CompletionRequest,
        on_chunk: ChunkFn,
    ) -> Pin<Box<dyn Future<Output = Result<Completion, ProviderError>> + Send>> {
        let client = self.client.clone();
        let key = self.api_key.clone();
        let endpoint = self.endpoint.clone();
        let mut chain = attempt_chain(&req.model, &self.fallbacks).into_iter();
        let report_cost = wants_cost(&endpoint);
        super::io::run(async move {
            let messages = build_messages(&req);
            let mut walk = Walk::default();
            while let Some(model) = walk.next(&mut chain) {
                let think = thinking::opt_in(&endpoint, true, req.max_tokens);
                let body = super::tokencap::for_endpoint(
                    &endpoint,
                    build_body(&model, &req, &messages, report_cost, think),
                );
                let started = std::sync::atomic::AtomicBool::new(false);
                match request_with_retry_streaming(
                    &client, &endpoint, &key, &body, &on_chunk, &started,
                )
                .await
                {
                    Ok(c)
                        if !req.tools.is_empty()
                            && c.calls.is_empty()
                            && c.text.trim().is_empty() =>
                    {
                        let think = thinking::opt_in(&endpoint, false, req.max_tokens);
                        let body = super::tokencap::for_endpoint(
                            &endpoint,
                            build_body(&model, &req, &messages, report_cost, think),
                        );
                        match request_with_retry(&client, &endpoint, &key, &body).await {
                            Ok(c) => return walk.answered(&model, c),
                            Err(e) if account_wide(&e) => return Err(e),
                            Err(e) => walk.failed(&model, e),
                        }
                    }
                    Ok(c) => return walk.answered(&model, c),
                    Err(e) if account_wide(&e) => return Err(e),
                    Err(e) => {
                        if started.load(std::sync::atomic::Ordering::SeqCst) {
                            return Err(e);
                        }
                        walk.failed(&model, e);
                    }
                }
            }
            walk.exhausted()
        })
    }
}

#[cfg(test)]
#[path = "openrouter_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "openrouterimage_tests.rs"]
mod image_tests;

#[cfg(test)]
#[path = "openrouterbill_tests.rs"]
mod bill_tests;
#[cfg(test)]
#[path = "openrouterthink_tests.rs"]
mod think_tests;

#[cfg(test)]
#[path = "chainstop_tests.rs"]
mod chainstop_tests;
