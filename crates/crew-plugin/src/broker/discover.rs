//! Roster discovery: which provider backs the project's stored specialists
//! (see [`super::specialists`]), and the final adapter list (API-backed
//! specialist agents + manifest plugin agents). Split from `registry` to keep
//! both under the line cap.
use std::sync::Arc;

use super::adapter::Adapter;
use super::apiadapter::specialist_agents;

pub use super::directs::{direct_by_name, DirectProvider, DIRECT};

/// Default OpenRouter fallback chain for the project's API-backed agents —
/// every catalog row marked `free`, in catalog order (currently three
/// Nvidia models and one Google: a throttle on one model rolls to the next
/// instead of failing the relay). Quality isn't the goal here. Derived from
/// `crew_hive::catalog` — the picker's free-tier badge and this fallback
/// chain must never drift apart, as they did when OpenRouter rotated all four
/// free slugs the same day. OpenRouter rotates its free models; override the
/// whole chain with a comma-separated `CREW_OPENROUTER_MODEL=slug1,slug2,…`
/// (a retired slug is skipped automatically when it errors).
pub(crate) fn default_openrouter_chain() -> Vec<String> {
    crew_hive::catalog::catalog()
        .iter()
        .filter(|m| m.free)
        .map(|m| {
            // Free rows are expected to carry OpenRouter-shaped model ids.
            // The fallback assumes `slug` is already OpenRouter-compatible.
            m.or_slug.unwrap_or(m.slug).to_string()
        })
        .collect()
}

/// Default Qwen chain for Alibaba Cloud DashScope (`DASHSCOPE_API_KEY`): the
/// most capable commercial alias first, rolling to cheaper tiers on limits.
/// Override with a comma-separated `CREW_DASHSCOPE_MODEL=slug1,slug2,…`.
/// qwen-max still leads. qwen3.8-max (catalogued, 1M window against
/// qwen-max's 32K) was measured live on 2026-09-29: its first token came
/// 1.5× later on a plain question and its first ANSWER token 2.2× later (it
/// thinks first), though 4× sooner on a tool call — and a slower plain reply
/// is the complaint smith has been fixing. `CREW_DASHSCOPE_MODEL=qwen3.8-max`
/// or `/model` puts it first. The floor was qwen-turbo until Alibaba retired
/// it on 2026-10-10; on 2026-10-20 it answered HTTP 429 to every call, so the
/// chain's floor was a model that never answers. qwen-flash is its named
/// successor and answered the same call. Alibaba retires all three on
/// 2027-03-01 and refuses NEW accounts from 2026-12-30 (depreciation page,
/// read 2026-12-28), so qwen3.8-max, which has no date, ends the chain.
pub(crate) const DEFAULT_DASHSCOPE_CHAIN: &[&str] =
    &["qwen-max", "qwen-plus", "qwen-flash", "qwen3.8-max"];

/// DashScope's model for [`crew_hive::ModelTier::Cheap`] work — the router's
/// one-line decision, a skill or tool pick, a far-command hint. It used to be
/// the chain head: qwen-max for a twelve-token `SHAPE: reply`, measured at
/// ~1.5 s where qwen-flash answers the same prompt in ~0.95 s. The chain stays
/// behind it as fallbacks, so a key or region without qwen-flash still gets
/// an answer. `CREW_DASHSCOPE_CHEAP_MODEL` overrides.
pub(crate) const DASHSCOPE_CHEAP_MODEL: &str = "qwen-flash";

/// The cheap model for a DashScope chain: the override, else qwen-flash.
pub(crate) fn dashscope_cheap(env: Option<String>) -> String {
    env.filter(|m| !m.trim().is_empty())
        .unwrap_or_else(|| DASHSCOPE_CHEAP_MODEL.to_string())
}

/// DashScope's OpenAI-compatible chat endpoint (international). Point
/// `CREW_DASHSCOPE_BASE_URL` at the China-region host if your key lives there.
const DASHSCOPE_ENDPOINT: &str =
    "https://dashscope-intl.aliyuncs.com/compatible-mode/v1/chat/completions";

/// The one chain parser, shared with the swarm's `AnthropicChain::from_env`.
pub(crate) use crew_hive::provider::parse_model_chain;

/// The provider backing the project's API-backed agents.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProviderKind {
    Mock,
    DashScope,
    OpenRouter,
    Anthropic,
    /// The Claude Code subscription, through `claude -p` — the API-shaped
    /// seam served by the same CLI the relay drives, so a Pro/Max plan
    /// carries swarm planning, judges and fan-outs, not only plain replies.
    ClaudeCli,
    /// One of the [`DIRECT`] rows. Carried by reference because the table is
    /// static, so this stays `Copy` and comparisons stay cheap.
    Direct(&'static DirectProvider),
}

impl ProviderKind {
    /// How this provider is named to a user and in `CREW_PROVIDER`. Not the
    /// `Debug` spelling: that nests the table row inside the variant and
    /// `/doctor` printed `direct(direct(openai))` for a while because of it.
    pub fn name(self) -> &'static str {
        match self {
            ProviderKind::Mock => "mock",
            ProviderKind::DashScope => "dashscope",
            ProviderKind::OpenRouter => "openrouter",
            ProviderKind::Anthropic => "anthropic",
            ProviderKind::ClaudeCli => "claude-code",
            ProviderKind::Direct(d) => d.name,
        }
    }
}

/// Resolve which provider backs the project's API-backed agents. The mock
/// (tests) always wins; then an explicit `CREW_PROVIDER` — which names any of
/// `dashscope|openrouter|anthropic` **or a [`DIRECT`] row** (`openai`,
/// `gemini`, `deepseek`), the pin being the only way to reach one of those
/// while another vendor's key is also set; then auto-discovery in preference
/// order — DashScope (paid Qwen) before OpenRouter (free chains) before
/// Anthropic before any direct vendor key.
pub fn pick_provider(force: Option<&str>, has_key: impl Fn(&str) -> bool) -> Option<ProviderKind> {
    pick_provider_with(force, has_key, |_| false)
}

/// [`pick_provider`] with the minted rung: `minted_serves(var)` says a
/// signed-in minting CLI stands a bearer in for `var` right now, and that
/// provider then outranks every pasted key — the same order `auth::resolve`
/// states, so `/doctor`'s "active" mark and the real routing agree.
pub fn pick_provider_with(
    force: Option<&str>,
    has_key: impl Fn(&str) -> bool,
    minted_serves: impl Fn(&str) -> bool,
) -> Option<ProviderKind> {
    if has_key("CREW_BROKER_MOCK_REPLY") {
        return Some(ProviderKind::Mock);
    }
    // An unknown forced name falls through to auto-discovery, as it always
    // has (a delegated pin like `claude-code` is `auth::resolve`'s business,
    // not this key-shaped path's).
    if let Some(k) = force.and_then(kind_for) {
        return Some(k);
    }
    if let Some(k) = super::auth::registry::minted()
        .into_iter()
        .find(|e| e.key_var.is_some_and(&minted_serves))
        .and_then(|e| kind_for(e.name))
    {
        return Some(k);
    }
    // The registry's keyed rows, in its (historic) discovery order — new
    // providers probe LAST there, so adding a row can never change which
    // provider an existing install resolves to.
    super::auth::registry::keyed()
        .into_iter()
        .find(|e| e.key_var.is_some_and(&has_key))
        .and_then(|e| kind_for(e.name))
}

/// The client-construction variant behind a registry name — the ONE place a
/// keyed provider name maps to code; discovery order and membership live in
/// `auth::registry`, and everything else iterates that table.
fn kind_for(name: &str) -> Option<ProviderKind> {
    match name.to_ascii_lowercase().as_str() {
        "dashscope" => Some(ProviderKind::DashScope),
        "openrouter" => Some(ProviderKind::OpenRouter),
        "anthropic" => Some(ProviderKind::Anthropic),
        // The registry name and the CLI's own: a `claude-code` pin is the
        // user's word, signed in or not (the CLI then says so itself).
        "claude-code" | "claude" => Some(ProviderKind::ClaudeCli),
        other => direct_by_name(other).map(ProviderKind::Direct),
    }
}

/// Which provider is pinned: `CREW_PROVIDER` if it names one, else the pin the
/// credential store recorded when a key was saved. Env wins, so an explicit
/// `CREW_PROVIDER=… crew` is never overridden by something crew stored itself.
///
/// Takes an already-loaded `store` so one request reads the file once — for
/// the pin AND the key it goes with (see [`key_for`]) — rather than once per
/// lookup.
pub(crate) fn forced_provider(store: &crate::credentials::Store) -> Option<String> {
    resolve_forced(std::env::var("CREW_PROVIDER").ok(), store.provider.clone())
}

/// The pure half of [`forced_provider`], so the precedence is testable without
/// the process environment or the real config directory.
fn resolve_forced(env: Option<String>, stored: Option<String>) -> Option<String> {
    env.filter(|v| !v.is_empty())
        .or_else(|| stored.filter(|v| !v.is_empty()))
}

/// The value backing `var` for THIS request: the process environment first,
/// then the credential store.
///
/// Read per request, exactly like the pin in [`forced_provider`] — and for the
/// same reason. `shellenv::hydrate()` imports the store into the environment
/// ONCE per broker process, at startup; the broker child is spawned when the
/// chat pane opens, and the key prompt only exists *inside* a chat pane, so a
/// key typed into crew is always written after the only import that would have
/// picked it up. Reading only the environment here meant a saved key never
/// reached the running broker at all — and, because saving one also writes the
/// provider pin (which IS re-read per request), it actively broke a working
/// session: `pick_provider` would return the pinned provider, this lookup
/// would find nothing, and `roster_with` would fall back to plugins only,
/// silently dropping the user's specialists until the pane was reopened.
///
/// Never logs the value.
///
/// A stored OAuth grant OUTRANKS a key (`refresh::key_stand_in` first): an
/// explicit sign-in (`/model <provider>`) is the most deliberate signal a user can send — the
/// same reasoning that puts an exported env var above the stored copy — and
/// grant-last meant a key sitting in a shell rc silently discarded a sign-in
/// the user just completed. `/logout` removes the grant and the key serves
/// again; a grant whose refresh fails falls back to the key too.
pub(crate) fn key_for(store: &crate::credentials::Store, var: &str) -> Option<String> {
    super::auth::refresh::key_stand_in(var)
        .or_else(|| super::auth::mint::key_stand_in(var))
        .or_else(|| key_raw(store, var))
}

/// [`key_for`] WITHOUT the grant rung — for the two places that must tell a
/// real key from a stand-in: the picker's "key present" label and the
/// grant-endpoint decision above.
pub(crate) fn key_raw(store: &crate::credentials::Store, var: &str) -> Option<String> {
    resolve_key_with(
        std::env::var(var).ok(),
        store.keys.get(var).cloned(),
        super::shellenv::crew_injected(var),
    )
}

/// The pure half of [`key_for`]. A variable exported non-empty into this
/// process WINS over the stored value — the most deliberate signal a user can
/// send, and the same precedence `shellenv::credential_imports` already
/// applies when it imports the store at startup.
///
/// `env_is_crew_injected` says whether the environment's value is crew's OWN
/// injection rather than the user's.
///
/// `shellenv::hydrate` copies stored keys into this process's environment so
/// child processes inherit them, but it runs once per broker process while the
/// store is re-read every request. Without this distinction, rotating a key in
/// a later session would update the store and change nothing: crew's startup
/// injection would outrank it on every request, and the user would get 401s
/// they could not fix without quitting crew. So for a variable crew injected
/// itself, the store wins — it is where that value came from in the first
/// place. The environment still wins for anything the USER exported.
fn resolve_key_with(
    env: Option<String>,
    stored: Option<String>,
    env_is_crew_injected: bool,
) -> Option<String> {
    let env = env.filter(|v| !v.is_empty());
    let stored = stored.filter(|v| !v.is_empty());
    if env_is_crew_injected {
        // Fall back to the environment when the store has since been emptied,
        // so a half-removed credential degrades to the old behaviour rather
        // than to no provider at all.
        return stored.or(env);
    }
    env.or(stored)
}

/// The provider this request resolves to, reading the pin and the keys the
/// same way: process environment first, credential store second. The single
/// answer to "which provider is active right now" — [`roster_with`],
/// `stdio::provider_resolves` and `doctor::gather` all come through here, so
/// none of them can disagree with the roster that actually gets built.
pub(crate) fn resolved_provider() -> Option<ProviderKind> {
    picked(&crate::credentials::load())
}

/// Switch the stored provider pin to whoever can actually serve `model`, if
/// that is not already the active provider and the user holds its key.
/// Returns the provider it moved to.
///
/// Choosing a model IS choosing a provider — `pick_provider`'s fixed order
/// would otherwise keep answering with whichever provider ranks first, so a
/// user with both an OpenAI and an Anthropic key who picked Claude would get
/// silence or an OpenAI reply. Requiring them to know `CREW_PROVIDER` exists
/// is the manual step this removes.
pub(crate) fn pin_provider_for_model(model: &str) -> Option<&'static str> {
    let store = crate::credentials::load();
    let active = picked(&store);
    // Only a NATIVE catalog row names a vendor to pin. An OpenRouter alias
    // (`anthropic/claude-sonnet-5`) or a `:free` row is a routing
    // instruction in itself and must not drag the pin somewhere else — and
    // that is decided by the catalog, not by the slug's shape: NVIDIA NIM's
    // own ids carry a slash (`nvidia/nemotron-3.5-lightning-30b-a3b`), so a
    // "contains `/`" test would leave a Nemotron pick unable to pin `nvidia`.
    let vendor = crew_hive::catalog::catalog()
        .iter()
        .find(|m| m.slug == model && !m.free)?
        .vendor;
    let (name, var) = match vendor {
        crew_hive::catalog::Vendor::Anthropic => ("anthropic", "ANTHROPIC_API_KEY"),
        crew_hive::catalog::Vendor::Alibaba => ("dashscope", "DASHSCOPE_API_KEY"),
        v => {
            let d = DIRECT.iter().find(|d| d.vendor == v)?;
            (d.name, d.var)
        }
    };
    let name = serves_vendor(name, var, active.map(|p| p.name()), |v| {
        key_for(&store, v).is_some()
    })?;
    crate::credentials::save_pin(name).ok().map(|()| name)
}

/// Pure: who to pin for a vendor whose native provider is `name` keyed by
/// `var` — that provider when its key (or minted bearer) serves; for
/// Anthropic, a signed-in Claude Code subscription when no key does (the
/// CLI runs the same model ids); `None` when nothing can, or when the
/// answer is already the active provider.
fn serves_vendor(
    name: &'static str,
    var: &str,
    active: Option<&str>,
    has_key: impl Fn(&str) -> bool,
) -> Option<&'static str> {
    let pick = if has_key(var) {
        name
    } else if name == "anthropic" && claude_code_signed_in() {
        "claude-code"
    } else {
        return None;
    };
    (active != Some(pick)).then_some(pick)
}

/// Whether the Claude Code CLI reports a live login (cached per process).
fn claude_code_signed_in() -> bool {
    super::auth::registry::by_name("claude-code")
        .and_then(|e| e.cli)
        .is_some_and(|c| {
            super::auth::probe::state_cached(&c) == super::auth::probe::CliAuth::SignedIn
        })
}

/// What to tell a user who has no provider at all — the one copy of it.
///
/// There were four wordings of this across the broker and the app, and they
/// drifted apart the moment a signed-in CLI became a valid answer (v0.6.39):
/// two of them went on naming three environment variables as the only way in,
/// for two more releases. Enumerating keys also stopped scaling at six
/// providers, so this names the friendliest route and points at the picker
/// rather than reciting a list that will be wrong again by the next release.
pub fn no_provider_advice() -> &'static str {
    no_provider_forms()[0]
}

/// The same advice at three lengths, longest first — for a surface with a
/// budget in ROWS rather than a stream to print to.
///
/// The chat pane's first screen has whatever rows the composer and footer
/// leave it, and on a quarter tile that is three: the long form was wrapped,
/// cut and marked, so the one sentence telling a new user how to start ended
/// mid-clause at `paste it at a Nemotron row…`. A shorter TRUE sentence beats
/// a longer cut one, and the way out of every one of these is the same
/// picker, so the short forms drop the routes and keep the door.
pub fn no_provider_forms() -> &'static [&'static str] {
    &[
        "free to start: get an NVIDIA key at build.nvidia.com (no card), open \
         /model and paste it at a Nemotron row — or sign in to claude, codex or \
         opencode and crew picks them up automatically, or add any provider key \
         from the model picker (/model).",
        "free to start: paste an NVIDIA key (build.nvidia.com, no card) into \
         /model, or sign in to claude or codex and crew picks it up.",
        "/model: sign in, or paste a key.",
    ]
}

/// Every provider that has a key right now, active or not, in discovery
/// order. `/doctor` reports the ones it is NOT using: with six providers and a
/// fixed order, a key that appears to do nothing needs an explanation more
/// than it needs a picker.
pub(crate) fn configured_providers() -> Vec<String> {
    let store = crate::credentials::load();
    super::auth::registry::keyed()
        .into_iter()
        .filter(|e| e.key_var.is_some_and(|v| key_for(&store, v).is_some()))
        .map(|e| e.name.to_string())
        .collect()
}

/// [`resolved_provider`] over an already-loaded store.
fn picked(store: &crate::credentials::Store) -> Option<ProviderKind> {
    // A signed-in (or pinned) Claude Code subscription serves this seam
    // through its own CLI — the order `auth::resolve` states, so the swarm
    // and the relay agree on who leads. Codex has no headless provider yet
    // and keeps falling through to keys.
    if let super::auth::Resolved::Delegated {
        agent: "claude", ..
    } = super::auth::resolved_live()
    {
        return Some(ProviderKind::ClaudeCli);
    }
    pick_provider_with(
        forced_provider(store).as_deref(),
        |k| key_for(store, k).is_some(),
        |k| super::auth::mint::key_stand_in(k).is_some(),
    )
}

/// The full adapter roster, in precedence order: stored specialists (see
/// [`super::specialists`]) composed over the picked provider — or, with no
/// provider, none at all — then every installed manifest plugin agent (see
/// [`super::plugins`]), then every installed built-in CLI agent (see
/// [`super::agents::append_installed`]).
///
/// The last two are appended whether or not a provider resolved, because
/// neither needs an API key: a manifest agent and a `claude`/`codex`/
/// `opencode` install both shell out to a CLI that carries its own sign-in.
/// A user with zero keys is therefore not a user with zero agents — which is
/// the whole point, and was not true until v0.6.39 despite the built-in
/// adapters having existed all along with no caller.
///
/// Manifests come before built-ins so an explicit local declaration wins the
/// name. A provider with nobody on it gets smith ([`super::houseagent`]). The mock roster stays free of both so end-to-end tests are
/// deterministic on any machine.
pub(crate) fn roster_with(
    overrides: &std::collections::HashMap<String, String>,
) -> Vec<Box<dyn Adapter>> {
    let store = crate::credentials::load();
    let served = provider_and_model_with(&store, roster_tier(picked(&store)));
    let mut agents = match &served {
        Some((provider, model)) => specialist_agents(provider.clone(), model, overrides),
        None => Vec::new(),
    };
    let who = super::approval::Requester::from_env();
    let real = !matches!(picked(&store), Some(ProviderKind::Mock));
    if real {
        // Theirs first, so a manifest wins the name: at the pane. For anyone else a manifest's
        // agent does not start, so it comes last and keeps nobody who would from the work.
        if who.is_present_human() {
            super::plugins::append(&mut agents, &who);
        }
        super::agents::append_installed(&mut agents, &who);
    }
    if let Some(served) = served {
        super::houseagent::fill(&mut agents, served, overrides);
    }
    if real && !who.is_present_human() {
        super::plugins::append(&mut agents, &who);
    }
    agents
}

/// The tier the roster's agents run on. A Claude Code subscription has no
/// per-token bill, and its own default is Opus, so the agents that answer in
/// the pane get the capable tier there: `@claude` ran Opus beside a roster on
/// Sonnet. Every provider billed by the token keeps `Standard`, and so do the
/// swarm and the one-shots, which pass their own tier.
fn roster_tier(provider: Option<ProviderKind>) -> crew_hive::ModelTier {
    match provider {
        Some(ProviderKind::ClaudeCli) => crew_hive::ModelTier::Capable,
        _ => crew_hive::ModelTier::Standard,
    }
}

/// [`provider_and_model`] with an explicit tier. Anthropic and the Claude CLI
/// map every tier to a model id; DashScope maps `Cheap` to
/// [`DASHSCOPE_CHEAP_MODEL`] and everything else to its chain head; OpenRouter
/// and the direct hosts use their chain head for every tier. Serves the
/// one-shot asks (via `provider_and_model`, pinned to `Cheap`), the specialist
/// roster (`roster_with`, [`roster_tier`]) and the swarm (`swarmconf::backend`).
pub(crate) fn provider_and_model_for(
    tier: crew_hive::ModelTier,
) -> Option<(Arc<dyn crew_hive::Provider>, String)> {
    provider_and_model_with(&crate::credentials::load(), tier)
}

/// [`provider_and_model_for`] over an already-loaded credential store: one
/// read of the store answers both "which provider" and "with which key", so a
/// request can never resolve a provider from the store and then fail to find
/// the key that goes with it.
fn provider_and_model_with(
    store: &crate::credentials::Store,
    tier: crew_hive::ModelTier,
) -> Option<(Arc<dyn crew_hive::Provider>, String)> {
    match picked(store)? {
        ProviderKind::Mock => {
            let reply = std::env::var("CREW_BROKER_MOCK_REPLY").unwrap_or_default();
            let provider = crew_hive::MockProvider { reply };
            Some((
                Arc::new(provider) as Arc<dyn crew_hive::Provider>,
                "mock".to_string(),
            ))
        }
        ProviderKind::DashScope => {
            let key = key_for(store, "DASHSCOPE_API_KEY")?;
            let chain = parse_model_chain(
                std::env::var("CREW_DASHSCOPE_MODEL").ok(),
                DEFAULT_DASHSCOPE_CHAIN
                    .iter()
                    .map(|s| s.to_string())
                    .collect(),
            );
            // Env override first; then the host the OAuth grant named (Qwen
            // tokens serve at portal.qwen.ai, not the key-shaped endpoint).
            // The endpoint must travel with the credential `key_for` chose:
            // gate on the stand-in actually serving — not on the grant merely
            // existing — so a grant whose refresh failed leaves the key on
            // ITS endpoint instead of pairing it with the grant's host. (The
            // second `key_stand_in` call is cheap: the first refreshed and
            // stored, so this one reads the fresh token.)
            let url = std::env::var("CREW_DASHSCOPE_BASE_URL")
                .ok()
                .filter(|v| !v.is_empty())
                .or_else(|| {
                    super::auth::refresh::key_stand_in("DASHSCOPE_API_KEY")
                        .is_some()
                        .then(|| super::auth::refresh::grant_chat_url("dashscope"))
                        .flatten()
                })
                .unwrap_or_else(|| DASHSCOPE_ENDPOINT.to_string());
            let model = match tier {
                crew_hive::ModelTier::Cheap => {
                    dashscope_cheap(std::env::var("CREW_DASHSCOPE_CHEAP_MODEL").ok())
                }
                _ => chain.first().cloned()?,
            };
            let provider = crew_hive::OpenRouterProvider::new(key)
                .with_endpoint(url)
                .with_fallbacks(chain);
            Some((Arc::new(provider) as Arc<dyn crew_hive::Provider>, model))
        }
        ProviderKind::OpenRouter => {
            // Not `from_env()`: that reads the environment only, and the key
            // may live in the store (see [`key_for`]).
            let provider =
                crew_hive::OpenRouterProvider::new(key_for(store, "OPENROUTER_API_KEY")?);
            let chain = parse_model_chain(
                std::env::var("CREW_OPENROUTER_MODEL").ok(),
                default_openrouter_chain(),
            );
            let model = chain.first().cloned()?;
            let provider = provider.with_fallbacks(chain);
            Some((Arc::new(provider) as Arc<dyn crew_hive::Provider>, model))
        }
        ProviderKind::Direct(d) => {
            let key = key_for(store, d.var)?;
            let chain = parse_model_chain(
                std::env::var(d.chain_env).ok(),
                d.chain.iter().map(|s| s.to_string()).collect(),
            );
            let url = std::env::var(d.base_url_env).unwrap_or_else(|_| d.endpoint.to_string());
            let model = chain.first().cloned()?;
            let provider = crew_hive::OpenRouterProvider::new(key)
                .with_endpoint(url)
                .with_fallbacks(chain);
            Some((Arc::new(provider) as Arc<dyn crew_hive::Provider>, model))
        }
        ProviderKind::ClaudeCli => {
            // `CREW_CLAUDE_MODEL` is the relay adapter's knob too, so one
            // setting steers both; else the tier's model, which the CLI
            // accepts by full name.
            let model = std::env::var("CREW_CLAUDE_MODEL")
                .ok()
                .filter(|m| !m.is_empty())
                .unwrap_or_else(|| tier.model_id().to_string());
            let provider = crew_hive::ClaudeCliProvider::new();
            Some((Arc::new(provider) as Arc<dyn crew_hive::Provider>, model))
        }
        ProviderKind::Anthropic => {
            // The minted bearer first — it outranks a key, as `key_for`
            // says — with its own auth headers; else the key (not
            // `from_env()`, same reason as OpenRouter above).
            let provider = match super::auth::mint::key_stand_in("ANTHROPIC_API_KEY") {
                Some(token) => crew_hive::AnthropicProvider::with_oauth(token),
                None => crew_hive::AnthropicProvider::new(key_raw(store, "ANTHROPIC_API_KEY")?),
            };
            // The official SDKs' base-URL seam, and how a test reaches a
            // loopback stub.
            let provider = match std::env::var("ANTHROPIC_BASE_URL")
                .ok()
                .filter(|v| !v.is_empty())
            {
                Some(base) => provider.with_base_url(&base),
                None => provider,
            };
            // A comma list walks as the direct vendors' does; unset, an ask for
            // a built-in tier id steps down the tiers (`anthropicrungs`). The cheap tier keeps
            // Haiku: a list that opens on Opus must not price every quick pick.
            let chain = parse_model_chain(std::env::var("CREW_ANTHROPIC_MODEL").ok(), Vec::new());
            let model = match (tier, chain.first()) {
                (crew_hive::ModelTier::Cheap, _) | (_, None) => tier.model_id().to_string(),
                (_, Some(first)) => first.clone(),
            };
            let provider = provider.with_fallbacks(chain);
            Some((Arc::new(provider) as Arc<dyn crew_hive::Provider>, model))
        }
    }
}

/// The default provider + a cheap model, for one-shot low-token asks that
/// need a custom system prompt and a small `max_tokens` — neither of which the
/// `Adapter` trait exposes (`ApiAdapter::call` always sends the role's fixed
/// system prompt and a 2048-token ceiling). Used by the Far pane's `!` command
/// suggestion ([`super::ask::suggest_far_command`]): a one-line shell hint
/// needs no deep reasoning, hence `ModelTier::Cheap`.
pub(crate) fn provider_and_model() -> Option<(Arc<dyn crew_hive::Provider>, String)> {
    provider_and_model_for(crew_hive::ModelTier::Cheap)
}

#[cfg(test)]
#[path = "discover_tests.rs"]
mod tests;
