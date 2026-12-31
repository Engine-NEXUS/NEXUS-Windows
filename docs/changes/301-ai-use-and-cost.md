# 301: AI use and cost (2026-12-28)

The owner wants to see what each day costs before a paid model is added, probably Claude Haiku 5.5.

## What was wrong

- `usage_counter.rs` counts requests by kind ("llm", "stt"). It knows no model, no tokens, no refusals and no price, and no
  page of the settings showed what a day costs.

## What changed

- **Settings, "AI Use & Cost"** (`AiCostPage.tsx`, `aiCostModel.ts`, `ai-cost.css`): cost, requests, tokens and seconds
  of audio for today and this month, per service, model and purpose; the last 30 days as bars; 12 months; how much of a free
  daily limit is used; the prices with source and date; a button that deletes the records.
- **`ai_usage.rs`** (new): one record per request: time, service, model, purpose, input, cached and output tokens,
  milliseconds of audio, and how it ended (answered, refused, failed, stopped waiting). Numbers and fixed words only. A model
  name that looks like a key or a sentence is stored as "other".
  - A writer thread saves the records. If it cannot keep up, a record is dropped, never an answer held up.
  - JSON lines in `ai_usage/` in the app data folder, at most 10 files of 2 MB (about 200,000 requests); then the oldest file
    goes. A crash spoils at most the line being written, and several programs can write at once.
- **`ai_prices.rs`** (new): the only price table. Every row was read on 2026-12-28 from the provider's own page, which the
  row names. Costs are worked out when the page is opened, so a corrected price also corrects the past.
- **`ai_usage_page.rs`** (new): the two commands `ai_usage_summary` and `ai_usage_clear`.
- Recorded where the answers come back: `router.rs` (Groq, Gemini, Cerebras), `stt_groq.rs`, `stt_deepgram.rs`, the Deepgram
  stream in `stt_stream.rs`, `vision.rs`, `screen_quick.rs`, `gemini_live.rs`, `tts_voice_provider.rs`, and the NEXUS server
  calls in `orchestrator.rs`, `network.rs` and `architect.rs`. No request to a service was changed.
- New setting `aiPaidSince`: which of Groq and Gemini the user pays for, and since when. Empty means the free plans.

The ledger and the shape of the totals come from `usage.rs` of `yemcube/bungeejump` (`THIRD_PARTY_NOTICES.md`).

## How to read the page

- A free plan costs $0.00. "Without the free plan" is what the same use would cost at the published prices.
- A model without a row in the table is "price unknown", never 0. `gemini-3.5-flash`, which the screen features can fall back
  to, is one: it is not on Google's price page.
- "Estimated": the service sent no token count, so NEXUS took four letters for one token; or the price is the nearest
  published one. Groq may send no counts in streamed answers unless the request asks for them (`stream_options`); that was
  left alone because it cannot be tried without a key. The NEXUS server never sends counts or its model.
- Google publishes no daily free limit per model, so there is a meter for Groq only. Where Groq itself says how many requests
  are left, that figure is shown.
- Claude Haiku 5.5: $0.10 per million tokens in and $0.50 out; five times as much for a prompt over 100,000 tokens.

## Tested (Linux, made-up data, stand-in servers, no keys)

- 104,000 records over 12 months from four writers at once: every figure equals a second, separate calculation in UTC, India,
  New York and Samoa, on the free and on a paid plan. A third calculation, a Python script outside the repository with exact
  fractions and the system's time zones, agreed on 120,000 whole and 100,000 partly damaged records in five zones, India and a
  zone with a half-hour clock change among them.
- Half-written lines, zero bytes, bytes that are not text and files cut at 40 random places: only the damaged line is lost, and
  the next record is safe. A clock that was wrong deletes nothing; records dated after today are reported.
- Refusals, time-outs, no connection and a request dropped half-way, against stand-in servers for the router (whole and
  streamed), speech-to-text, the screen answer, the Deepgram stream and the live call.
- Speed, release build: 110,000 records (8.3 MB) are read and added up in about 85 ms with under 1 MB of extra memory. From the
  click to the finished page: 85 to 169 ms over 36 openings in Chromium, starting a separate reader program included. One
  opening while a compiler ran beside it took 492 ms. Recording one request took at most 0.06 ms in 20,000.
- The page in Light and Dark was looked at in screenshots; switch, period, chart and delete button were used there.
- Rust tests on Linux: 4438 pass on the unchanged base, 4464 here, none fail. `ci-local.mjs --fast`: the same results as the
  base. Its four Rust checks fail on Linux on both, because code only Windows uses counts as unused there and `ocr_probe.rs`
  needs Windows; the list of unused code is the same on both.

## Not tested live

- No real service was asked: that Groq, Gemini, Cerebras, Deepgram and the NEXUS server send their counts in the form expected
  is taken from their documentation. For the Gemini live call it is assumed that each count covers one turn.
- Not run on Windows, nor inside the real settings window. The time above is from the cloud machine, not the owner's laptop.
- `vision.rs`, `stt_deepgram.rs` (recordings), `tts_voice_provider.rs`, `orchestrator.rs`, `network.rs` and `architect.rs`
  have fixed addresses, so there only the shared recorder is tested, not each call.
- The costs were not compared with a bill.
