//! Approximate per-model API pricing, used to attach a dollar cost to token
//! usage when the provider doesn't report one exactly (OpenRouter does; see
//! `provider::openai_http`). Rates are micro-USD per 1M tokens, matched by
//! substring on the model slug (longest pattern first), so provider prefixes
//! (`anthropic/claude-sonnet-5`) and date suffixes (`qwen-plus-2025-12-01`,
//! `qwen-max-latest`) both hit, and `qwen3-max` finds its own row rather
//! than `qwen-max`'s. Unknown models cost 0 — the footer hides the `$`
//! segment rather than invent a number.
use crate::provider::Completion;

/// (slug substring, input, output, cached input) in µ$/Mtok. Order does not
/// matter — the longest matching pattern wins. The cached column is what a
/// prompt-cache HIT costs (`Completion::cached_input_tokens`); where no
/// cached rate has been checked it repeats the input rate, so a cache hit is
/// never billed below what the provider published.
const RATES: &[(&str, u64, u64, u64)] = &[
    // Anthropic list prices, 2026-09, from Anthropic's model table. A cache
    // write is 1.25× input ([`WRITE_NUM`]/[`WRITE_DEN`], the 5-minute cache);
    // a cache read is the table's own rate, 0.1× input on most rows but not
    // all. The family rows price the older models; a newer model that
    // changed price has its own, longer row, spelled both ways because
    // OpenRouter's alias writes the version with a dot (`claude-opus-5.5`).
    ("claude-opus", 5_000_000, 25_000_000, 500_000),
    ("claude-opus-5-5", 4_000_000, 20_000_000, 200_000),
    ("claude-opus-5.5", 4_000_000, 20_000_000, 200_000),
    // Opus 5.6 and Sonnet 5.6 kept the 5.5 prices, cache reads included.
    ("claude-opus-5-6", 4_000_000, 20_000_000, 200_000),
    ("claude-opus-5.6", 4_000_000, 20_000_000, 200_000),
    ("claude-sonnet", 3_000_000, 15_000_000, 300_000),
    // Sonnet 5 and 5.5 (either spelling) share a list price; a 5.5 cache
    // read is 5% of input (the 2026-10 table), Sonnet 5's the usual 10%.
    ("claude-sonnet-5", 2_000_000, 10_000_000, 200_000),
    ("claude-sonnet-5-5", 2_000_000, 10_000_000, 100_000),
    ("claude-sonnet-5.5", 2_000_000, 10_000_000, 100_000),
    ("claude-sonnet-5-6", 2_000_000, 10_000_000, 100_000),
    ("claude-sonnet-5.6", 2_000_000, 10_000_000, 100_000),
    ("claude-haiku", 1_000_000, 5_000_000, 100_000),
    // Haiku 5.5 (2026-10-07) is priced in two tiers by prompt length; this is
    // the ≤100K tier, the one a Cheap-tier call lands in.
    ("claude-haiku-5-5", 100_000, 500_000, 10_000),
    ("claude-haiku-5.5", 100_000, 500_000, 10_000),
    ("claude-fable", 10_000_000, 50_000_000, 1_000_000),
    // Fable 5.2 (2026-11-09, $8/$40 on Anthropic's pricing page, read
    // 2026-11-22). Its cache-read rate was not read: 10% of input, the
    // higher of the family's two, so the estimate errs high.
    ("claude-fable-5-2", 8_000_000, 40_000_000, 800_000),
    ("claude-fable-5.2", 8_000_000, 40_000_000, 800_000),
    ("claude-fable-5-1", 10_000_000, 50_000_000, 250_000),
    ("claude-fable-5.1", 10_000_000, 50_000_000, 250_000),
    // Qwen / DashScope, International (Singapore) deployment — Alibaba Cloud
    // Model Studio "Model pricing",
    // https://www.alibabacloud.com/help/en/model-studio/model-pricing, read
    // 2026-09-28 (page last updated that day). A model priced in tiers by
    // input length is at its LOWEST tier here (qwen-flash and qwen-plus
    // ≤256K, qwen3-max and qwen3-coder-* ≤32K): a longer prompt costs more
    // than this says. qwen-plus and qwen-turbo output is the non-thinking
    // price; their thinking-mode output is dearer ($4 and $0.5 per M).
    // Cached input is the implicit cache's 20% of input — "Context Cache",
    // https://www.alibabacloud.com/help/en/model-studio/context-cache, same
    // day — which every model below supports and crew cannot turn off.
    ("qwen-flash", 50_000, 400_000, 10_000),
    ("qwen-turbo", 50_000, 200_000, 10_000),
    ("qwen-plus", 400_000, 1_200_000, 80_000),
    ("qwen-max", 1_600_000, 6_400_000, 320_000),
    ("qwen3-max", 1_200_000, 6_000_000, 240_000),
    ("qwen3-coder-plus", 1_000_000, 5_000_000, 200_000),
    ("qwen3-coder-flash", 300_000, 1_500_000, 60_000),
    // The 3.7/3.8 rows' own model pages (…/model-studio/qwen3-8-max and
    // siblings), 2026-09-29: one tier to 1M, and the implicit-cache read the
    // page lists — below the 20% above for both 3.8 models.
    ("qwen3.8-max", 2_000_000, 6_000_000, 250_000),
    // Model Studio's models + pricing pages, Singapore, read 2026-11-22.
    ("qwen4-max", 1_500_000, 4_500_000, 75_000),
    ("qwen3.8-flash", 150_000, 470_000, 16_000),
    ("qwen3.7-max", 2_500_000, 7_500_000, 500_000),
    // Any other qwen3-coder slug, at the plus rate; its cache rate unknown.
    ("qwen3-coder", 1_000_000, 5_000_000, 1_000_000),
    // OpenAI, 2026-07 — cached rates not checked, so full input.
    ("gpt-4o-mini", 150_000, 600_000, 150_000),
    ("gpt-4o", 2_500_000, 10_000_000, 2_500_000),
    ("gpt-4.1-mini", 400_000, 1_600_000, 400_000),
    ("gpt-4.1", 2_000_000, 8_000_000, 2_000_000),
    // OpenAI's pricing and model pages, 2026-09-29, short-context tier
    // (a prompt past 272K costs more), with the cached rate they list.
    ("gpt-5", 1_250_000, 10_000_000, 125_000),
    ("gpt-5.5", 5_000_000, 30_000_000, 500_000),
    ("gpt-6-sol", 2_000_000, 10_000_000, 200_000),
    ("gpt-6.1-sol", 2_000_000, 10_000_000, 100_000),
    ("gpt-6-luna", 100_000, 500_000, 10_000),
    ("gpt-6-astra", 10_000_000, 50_000_000, 1_000_000),
    // Google, ai.google.dev/gemini-api/docs/pricing, 2026-09-29, at the
    // ≤200K tier. 3.8 Flash is at its introductory rate, which Google says
    // lasts to 2026-12-31 and then doubles ($1.50 / $7.50).
    // Gemini 4 Argon's launch price, to 2026-11-30 ($4/$20 after).
    // Introductory $2/$10 ends 2026-11-30 (AI Studio pricing, read
    // 2026-11-22); this is the rate from 2026-12-01, so a run in the last
    // week of the intro is estimated high rather than a month of runs low.
    ("gemini-4-argon", 4_000_000, 20_000_000, 200_000),
    ("gemini-3.8-flash", 750_000, 3_750_000, 75_000),
    ("gemini-3.1-pro", 2_000_000, 12_000_000, 200_000),
    ("gemini-2.5-pro", 1_250_000, 10_000_000, 125_000),
    // DeepSeek — cached rates not checked, so full input.
    ("deepseek-reasoner", 550_000, 2_190_000, 550_000),
    // DeepSeek V4, api-docs.deepseek.com pricing, 2026-09-29, at the PEAK
    // rate (weekday 01–04 and 06–10 UTC); off-peak is half, so this
    // over-reads most of the day rather than under-read at peak.
    ("deepseek-flash", 300_000, 1_200_000, 6_000),
    ("deepseek-v4-pro", 1_320_000, 3_960_000, 44_000),
    ("deepseek", 270_000, 1_100_000, 270_000),
    // Moonshot / Kimi — cached rate not checked, so full input.
    ("kimi-k2", 600_000, 2_500_000, 600_000),
    // NVIDIA NIM (build.nvidia.com): crew's free first-run key, and the free
    // developer tier has no per-token price. Listed at 0 rather than left
    // out, because an unlisted model is billed at its TIER's Claude model
    // (`harness::billed`) — a free call read as a Haiku one. OpenRouter's
    // paid `nvidia/…` slugs report their own cost, which outranks this row.
    ("nvidia/", 0, 0, 0),
];

/// What writing a token INTO a prompt cache costs, as a fraction of input:
/// 1.25× on both hosts that report writes (Anthropic's 5-minute cache,
/// DashScope's explicit cache).
const WRITE_NUM: u64 = 5;
const WRITE_DEN: u64 = 4;

/// `model`'s (input, output, cached input) rates, or `None` when unlisted.
/// An OpenRouter `:free` slug is free whatever it is a variant of — checked
/// first, since `qwen/qwen3-coder:free` also contains a paid row's pattern.
fn rates(model: &str) -> Option<(u64, u64, u64)> {
    let m = model.to_ascii_lowercase();
    if m.ends_with(":free") {
        return Some((0, 0, 0));
    }
    RATES
        .iter()
        .filter(|(pat, ..)| m.contains(pat))
        .max_by_key(|(pat, ..)| pat.len())
        .map(|&(_, i, o, c)| (i, o, c))
}

/// The (input, output) µ$/Mtok rates for `model`, or `None` when the list
/// has never heard of it — which is a different answer from "free", and the
/// one a caller with a fallback estimate needs.
pub fn rate(model: &str) -> Option<(u64, u64)> {
    rates(model).map(|(i, o, _)| (i, o))
}

/// Approximate cost of one reply in micro-USD; 0 when the model is unknown.
pub fn cost_microusd(model: &str, input_tokens: u32, output_tokens: u32) -> u64 {
    let Some((in_rate, out_rate)) = rate(model) else {
        return 0;
    };
    (in_rate * u64::from(input_tokens) + out_rate * u64::from(output_tokens)) / 1_000_000
}

/// Approximate cost of `c` at `model`'s rates, cache included: the prompt's
/// cache hits at the cached rate, its cache writes at 1.25× input, the rest
/// at the input rate. 0 when the model is unknown.
pub fn usage_cost(model: &str, c: &Completion) -> u64 {
    let Some((in_rate, out_rate, cached_rate)) = rates(model) else {
        return 0;
    };
    let read = u64::from(c.cached_input_tokens);
    let written = u64::from(c.cache_write_tokens);
    let fresh = u64::from(c.input_tokens).saturating_sub(read + written);
    (in_rate * fresh
        + cached_rate * read
        + in_rate * written * WRITE_NUM / WRITE_DEN
        + out_rate * u64::from(c.output_tokens))
        / 1_000_000
}

/// The listed model to price `c` at: the model that answered, else the one
/// `requested` — a response may spell its model in a way no row matches,
/// and the model asked for is then a nearer guess than none. `None` when
/// neither is listed.
pub fn priced_as<'a>(requested: &'a str, c: &'a Completion) -> Option<&'a str> {
    [c.model.as_str(), requested]
        .into_iter()
        .find(|m| rate(m).is_some())
}

/// [`usage_cost`] at [`priced_as`]'s model, or `None` when neither the
/// model that answered nor the one asked for is listed.
pub fn estimate(requested: &str, c: &Completion) -> Option<u64> {
    priced_as(requested, c).map(|m| usage_cost(m, c))
}

#[cfg(test)]
#[path = "pricing_tests.rs"]
mod tests;
