//! What each AI service costs: the one price table behind the "AI use and cost" page.
//!
//! Every row was read from the provider's own page on [`CHECKED`]; `source` is that page. To add a model, add a row. A
//! model without a row is shown as "price unknown", never as 0. A price that changes on a known date gets a second row
//! with `from`, so records made before that date keep the old price.
//!
//! The lookup and cost idea come from `usage.rs` of github.com/yemcube/bungeejump at commit bec5979 (Apache-2.0,
//! see THIRD_PARTY_NOTICES.md). Changed here: a table instead of name guessing, whole numbers instead of floating point,
//! prices by date and by prompt length, audio, free plans.

use serde::Serialize;

/// The day the pages were read.
pub(crate) const CHECKED: &str = "2026-12-28";

/// Prices in micro-dollars (0.000001 USD) per million tokens, or per hour of audio. $0.10 per million = 100_000.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Rates {
    pub input: u64,
    /// Input the service had already seen and read from its cache.
    pub cached: u64,
    /// Input the service was asked to put in its cache (only Claude reports it).
    pub cache_write: u64,
    pub output: u64,
    pub audio_hour: u64,
    /// The service bills at least this much audio per request.
    pub min_audio_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DailyLimit {
    pub requests: u64,
    pub tokens: u64,
    pub audio_secs: u64,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Price {
    pub service: &'static str,
    pub model: &'static str,
    /// First day (UTC) this row holds; "" = always.
    pub from: &'static str,
    /// This row holds for prompts of more than this many tokens.
    pub over_prompt: u64,
    /// `None`: the provider names no price per token or per hour.
    pub rates: Option<Rates>,
    /// The service's free plan includes this model.
    pub free: bool,
    /// The free plan's published daily limit; 0 = no such limit published.
    pub limit: DailyLimit,
    /// The figure is the nearest published one, not exactly this case (`note` says why).
    pub approx: bool,
    pub source: &'static str,
    pub note: &'static str,
}

const CLAUDE: &str = "https://platform.claude.com/docs/en/about-claude/pricing";
const GROQ: &str = "https://console.groq.com/docs/models";
const GROQ_VOICE: &str = "https://console.groq.com/docs/text-to-speech/orpheus";
const GEMINI: &str = "https://ai.google.dev/gemini-api/docs/pricing";
const GEMINI_LIMITS: &str = "Google publishes no daily limit for this model; AI Studio shows yours.";
const CEREBRAS: &str = "https://inference-docs.cerebras.ai/models/openai-oss";
const DEEPGRAM: &str = "https://deepgram.com/pricing";

const NO_LIMIT: DailyLimit = DailyLimit { requests: 0, tokens: 0, audio_secs: 0 };

const fn tokens(input: u64, cached: u64, cache_write: u64, output: u64) -> Option<Rates> {
    Some(Rates { input, cached, cache_write, output, audio_hour: 0, min_audio_ms: 0 })
}
const fn audio(audio_hour: u64, min_audio_ms: u64) -> Option<Rates> {
    Some(Rates { input: 0, cached: 0, cache_write: 0, output: 0, audio_hour, min_audio_ms })
}
const fn row(service: &'static str, model: &'static str, rates: Option<Rates>, source: &'static str) -> Price {
    Price { service, model, from: "", over_prompt: 0, rates, free: false, limit: NO_LIMIT, approx: false, source, note: "" }
}
const fn groq(model: &'static str, rates: Option<Rates>, requests: u64, tokens: u64, audio_secs: u64, note: &'static str) -> Price {
    Price { free: true, limit: DailyLimit { requests, tokens, audio_secs }, note, ..row("groq", model, rates, GROQ) }
}
const fn gemini(model: &'static str, from: &'static str, rates: Option<Rates>) -> Price {
    Price { free: true, from, note: GEMINI_LIMITS, ..row("gemini", model, rates, GEMINI) }
}

const GROQ_CACHE: &str = "Input read from the cache costs half (console.groq.com/docs/prompt-caching).";
const GROQ_AUDIO: &str = "Every request is billed as at least 10 seconds (console.groq.com/docs/speech-to-text).";

/// Rows of one model stand together; the last one that fits a record is used (later `from`, higher `over_prompt`).
pub(crate) const PRICES: &[Price] = &[
    // Claude: no free plan. Not used by NEXUS yet; here so the first request already has its price.
    row("claude", "claude-haiku-5-5", tokens(100_000, 10_000, 125_000, 500_000), CLAUDE),
    Price {
        over_prompt: 100_000,
        note: "Prompts of more than 100,000 tokens cost five times as much.",
        ..row("claude", "claude-haiku-5-5", tokens(500_000, 50_000, 625_000, 2_500_000), CLAUDE)
    },
    row("claude", "claude-haiku-4-5", tokens(1_000_000, 100_000, 1_250_000, 5_000_000), CLAUDE),
    row("claude", "claude-sonnet-5-6", tokens(2_000_000, 100_000, 2_500_000, 10_000_000), CLAUDE),
    row("claude", "claude-opus-5-6", tokens(4_000_000, 200_000, 5_000_000, 20_000_000), CLAUDE),
    row("claude", "claude-fable-5-2", tokens(8_000_000, 200_000, 10_000_000, 40_000_000), CLAUDE),
    // Groq: the limits are the free plan's (console.groq.com/docs/rate-limits), counted per model.
    groq("openai/gpt-oss-120b", tokens(330_000, 165_000, 330_000, 710_000), 100, 200_000, 0, GROQ_CACHE),
    groq("openai/gpt-oss-20b", tokens(170_000, 85_000, 170_000, 360_000), 100, 200_000, 0, GROQ_CACHE),
    groq("whisper-large-v3", audio(111_000, 10_000), 100, 0, 7_200, GROQ_AUDIO),
    groq("whisper-large-v3-turbo", audio(40_000, 10_000), 100, 0, 7_200, GROQ_AUDIO),
    Price { source: GROQ_VOICE, ..groq("canopylabs/orpheus-v1-english", None, 100, 0, 0, "Groq bills this voice by letters ($22 per million), which NEXUS does not count.") },
    // Gemini. Cached input is priced as published; the free plan has none.
    gemini("gemini-3.5-flash-lite", "", tokens(300_000, 30_000, 300_000, 2_500_000)),
    Price {
        approx: true,
        note: "Google's moving name for its newest Flash-Lite; priced as Gemini 3.5 Flash-Lite.",
        ..gemini("gemini-flash-lite-latest", "", tokens(300_000, 30_000, 300_000, 2_500_000))
    },
    gemini("gemini-3.8-flash", "", tokens(750_000, 75_000, 750_000, 3_750_000)),
    gemini("gemini-3.8-flash", "2027-01-01", tokens(1_500_000, 150_000, 1_500_000, 7_500_000)),
    gemini("gemini-3.6-flash", "", tokens(750_000, 75_000, 750_000, 3_750_000)),
    gemini("gemini-3.6-flash", "2027-01-01", tokens(1_500_000, 150_000, 1_500_000, 7_500_000)),
    Price {
        approx: true,
        note: "Sound and text have different prices; all of it is counted at the higher price for sound.",
        ..gemini("gemini-4-live", "", tokens(3_000_000, 3_000_000, 3_000_000, 12_000_000))
    },
    // Cerebras: a one-time trial credit instead of a free plan. Cached input costs the same.
    row("cerebras", "gpt-oss-120b", tokens(350_000, 350_000, 350_000, 750_000), CEREBRAS),
    Price {
        approx: true,
        note: "Only the price for live audio is published; finished recordings cost less. New accounts get $200 of credit.",
        ..row("deepgram", "nova-2", audio(350_000, 0), DEEPGRAM)
    },
    // The NEXUS server answers with its own Cloudflare account; it names no model and no tokens.
    Price {
        free: true,
        note: "Answered by the NEXUS server with its own Cloudflare allowance (10,000 free units a day).",
        ..row("worker", "nexus-server", None, "https://developers.cloudflare.com/workers-ai/platform/pricing/")
    },
];

/// Is `model` the model of this row? A dated or numbered build ("claude-haiku-5-5-20261015", "...-001") counts too.
fn same_model(row: &str, model: &str) -> bool {
    match model.strip_prefix(row) {
        Some("") => true,
        Some(rest) => rest.strip_prefix('-').is_some_and(|n| n.len() >= 3 && n.bytes().all(|b| b.is_ascii_digit())),
        None => false,
    }
}

/// Every row for a model; empty = the price is unknown.
pub(crate) fn rows(service: &str, model: &str) -> Vec<&'static Price> {
    PRICES.iter().filter(|p| p.service == service && same_model(p.model, model)).collect()
}

/// The row for one request: made on `day` (UTC, "2026-12-28") with a prompt of `prompt` tokens.
pub(crate) fn pick(rows: &[&'static Price], day: &str, prompt: u64) -> Option<&'static Price> {
    rows.iter().rev().find(|p| p.from <= day && (p.over_prompt == 0 || prompt > p.over_prompt)).copied()
}

/// The cost of one request in pico-dollars (a millionth of a millionth of a dollar). Whole numbers, so sums are exact:
/// micro-dollars per million tokens is the same figure as pico-dollars per token. `input` includes `cached` and
/// `cache_write`.
pub(crate) fn cost(r: &Rates, input: u64, cached: u64, cache_write: u64, output: u64, audio_ms: u64) -> u64 {
    let plain = input.saturating_sub(cached).saturating_sub(cache_write);
    let part = |n: u64, rate: u64| n as u128 * rate as u128;
    let sound = if audio_ms == 0 || r.audio_hour == 0 {
        0
    } else {
        // ms * micro-dollars per hour / 3.6, rounded to the nearest pico-dollar
        (part(audio_ms.max(r.min_audio_ms), r.audio_hour) * 5 + 9) / 18
    };
    let sum = part(plain, r.input) + part(cached, r.cached) + part(cache_write, r.cache_write) + part(output, r.output) + sound;
    u64::try_from(sum).unwrap_or(u64::MAX)
}
