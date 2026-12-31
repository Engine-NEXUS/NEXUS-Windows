# 294: Steps that worked are remembered

Status 2026-12-27: built and run live in the separate test copy; in the daily copy since 23:45 the same day (build `bb91d8c113d03bdf`). Nothing committed.

## What was wrong

In Ghost mode a request no built-in command understands is planned by an AI model (setting "Ghost: plan requests it doesn't know", off
by default). The same request was planned again every time.

## What changed

- New `remembered_steps.rs`, copied from bungeejump (`bec5979`, Apache-2.0: `memory.rs`, parts of `lib.rs`). The same request in the
  same app runs the steps that worked before, without a model.
- Remembered only when the plan ran to its end and **every** step was seen to work. Never for requests that write something ("draft an
  email"), point at something ("make it bigger"), or happen in a drawing app.
- Every replayed step passes the same refusals as a new one (send, delete, pay). If a step no longer fits, NEXUS stops, says so and
  forgets those steps. If nothing had run yet, it plans again.
- Similar requests that worked go to the model as a hint. Typed text is masked there.
- The file is encrypted with the key of NEXUS's memory and holds at most 200 requests.
- By voice: "what steps do you remember", "forget those steps", "forget all the steps you learned".
- bungeejump's `names.rs` (names that sound alike) was not copied: NEXUS already has this in `app_registry.rs`.

**Also fixed:** three Ghost requests in a row crashed the test build, because each queued request ran inside the one before it. The
queue is now worked off by the first one only.

## Tested live

On the hidden test desktop, with a stand-in for the window in front (there is none there):

- A request was planned and carried out (Character Map opened), then asked again without a plan at hand: the same step ran, "without a
  model" in the log. The first plan came from a file; a second one came from the real Gemini model.
- "What steps do you remember", "forget those steps", "forget all the steps you learned" did what they say.
- Three requests in a row: worked off one after the other, no crash.

## Not tested

- Real clicks and shortcuts in a replay (the hidden desktop refuses them), and a remembered step that no longer fits.
- The owner's own apps. The feature does nothing there until the planning setting is on
  and a model key works: the daily copy has no Gemini key, and Groq refuses the one it has.
