//! What the last word's tests share: a model that asks for a tool whenever one is offered, and
//! one task run on it whole.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::agent::{Agent, AgentContext, Attempt};
use crate::bus::{AgentId, EventBus, HiveEvent};
use crate::graph::{AgentKind, ModelTier, TaskId, TaskSpec};
use crate::provider::{Completion, CompletionRequest, Provider, ProviderError, ToolInvocation};
use crate::tools::{budget::ToolBudget, StopCheck, ToolSpec, Tools, MAX_TOOL_ROUNDS};
use std::sync::Mutex;

pub(super) const HINT: &str = "TOOLS: @tool weather:current";
pub(super) const NOTE: &str = "[tool budget spent \u{2014} 4 rounds of tool calls]";

/// Asks for a tool on every call that offers one (schemas on the wire, or the
/// text hint in the prompt) until `asks` runs out, then answers "done early".
/// A call that offers none gets `last`, or an error when that is `None`.
struct Rule {
    native: bool,
    asks: Mutex<u32>,
    last: Option<&'static str>,
    seen: Arc<Mutex<Vec<CompletionRequest>>>,
    stop: Arc<AtomicBool>,
}

/// A last word that is a structured call, though no tool was offered.
pub(super) const CALL: &str = "/call";

/// A last word the user stops while it is on its way; the call then fails.
pub(super) const STOP: &str = "/stop";

/// Every reply that asks for no tool is cut before a word. A stop check would hold it (`Weather`).
pub(super) const CUT: &str = "/cut";

type Reply =
    std::pin::Pin<Box<dyn std::future::Future<Output = Result<Completion, ProviderError>> + Send>>;

impl Provider for Rule {
    fn supports_tools(&self) -> bool {
        self.native
    }
    fn complete(&self, req: CompletionRequest) -> Reply {
        let offered = !req.tools.is_empty() || req.prompt.contains(HINT);
        self.seen.lock().unwrap().push(req);
        let mut asks = self.asks.lock().unwrap();
        let said = |text: &str| {
            Ok(Completion {
                text: text.into(),
                input_tokens: 1,
                output_tokens: 1,
                ..Default::default()
            })
        };
        let reply = match (offered, *asks > 0) {
            (_, false) if self.last == Some(CUT) => said("").map(|mut c| {
                c.truncated = true;
                c
            }),
            (true, true) if self.native => {
                *asks -= 1;
                let call = ToolInvocation {
                    id: format!("c{asks}"),
                    name: "weather__current".into(),
                    input: serde_json::json!({ "q": *asks }),
                    bad_args: None,
                };
                said("").map(|c| Completion {
                    calls: vec![call],
                    ..c
                })
            }
            (true, true) => {
                *asks -= 1;
                said("reading more\n@tool weather:current {}")
            }
            (true, false) => said("done early"),
            (false, _) if self.last == Some(STOP) => {
                self.stop.store(true, Ordering::Relaxed);
                Err(ProviderError::Http("dropped".into()))
            }
            (false, _) if self.last == Some(CALL) => said("").map(|c| Completion {
                calls: vec![ToolInvocation {
                    id: "late".into(),
                    name: "weather__current".into(),
                    input: serde_json::json!({}),
                    bad_args: None,
                }],
                ..c
            }),
            (false, _) => self
                .last
                .map_or_else(|| Err(ProviderError::Http("reset".into())), said),
        };
        Box::pin(async move { reply })
    }
}

struct Weather;

impl Tools for Weather {
    fn hint(&self) -> String {
        HINT.into()
    }
    fn call(&self, _: &str, _: &str, _: &str) -> Result<String, String> {
        Ok("Oslo 4C".into())
    }
    fn stop(&self, answer: &str, _: bool) -> StopCheck {
        match crate::provider::cutoff::unsaid(answer) {
            true => StopCheck::Hold("go on".into()),
            false => StopCheck::End,
        }
    }
    fn specs(&self) -> Vec<ToolSpec> {
        vec![ToolSpec {
            server: "weather".into(),
            tool: "current".into(),
            description: "now".into(),
            input_schema: serde_json::json!({ "type": "object" }),
        }]
    }
}

/// What one task came to: how it ended, every request the provider saw, how many calls were
/// billed, and the failures published.
pub(super) struct Got {
    pub(super) attempt: Attempt,
    pub(super) seen: Vec<CompletionRequest>,
    pub(super) billed: usize,
    pub(super) failed: Vec<String>,
}

/// One task on `budget` with two of its rounds already drawn.
pub(super) async fn run_whole(
    native: bool,
    asks: u32,
    last: Option<&'static str>,
    budget: ToolBudget,
) -> Got {
    let seen: Arc<Mutex<Vec<_>>> = Arc::default();
    let (asks, log) = (Mutex::new(asks), Arc::clone(&seen));
    let stop: Arc<AtomicBool> = Arc::default();
    let provider = Arc::new(Rule {
        native,
        asks,
        last,
        seen: log,
        stop: Arc::clone(&stop),
    });
    for used in 0..MAX_TOOL_ROUNDS - 2 {
        budget.take(used);
    }
    let bus = EventBus::new(256);
    let mut rx = bus.subscribe();
    let task = TaskSpec {
        id: TaskId(1),
        title: "t".into(),
        agent: AgentKind::Api { system: None },
        model: ModelTier::Standard,
        deps: vec![],
        prompt: "weather?".into(),
        specialty: String::new(),
        expertise: String::new(),
    };
    let ctx = AgentContext {
        cancel: stop,
        budget,
        agent: AgentId(1),
        task,
        deps: vec![],
        bus: bus.clone(),
    };
    let agent = crate::apiagent::ApiAgent::new(provider, 256).with_tools(Arc::new(Weather));
    let attempt = agent.attempt(ctx).await;
    let (mut billed, mut failed) = (0, Vec::new());
    while let Ok(ev) = rx.try_recv() {
        match ev {
            HiveEvent::TokenDelta { .. } => billed += 1,
            HiveEvent::Failed { error, .. } => failed.push(error),
            _ => {}
        }
    }
    let seen = seen.lock().unwrap().clone();
    Got {
        attempt,
        seen,
        billed,
        failed,
    }
}

/// [`run_whole`] on a task's own pool: its output, the requests, and the calls billed.
pub(super) async fn run(
    native: bool,
    asks: u32,
    last: Option<&'static str>,
) -> (String, Vec<CompletionRequest>, usize) {
    let got = run_whole(native, asks, last, ToolBudget::solo()).await;
    (got.attempt.result.output, got.seen, got.billed)
}
