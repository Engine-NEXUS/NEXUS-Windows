# 287: Both wake gates repaired (plan 270, steps 2 and 3)

Status 2026-12-27: code written, tests pass, run live in the isolated copy. In the daily copy since 2026-12-27 18:06
(identity f897fd272ec494f7, before it 6ae646d81d53b2ea). **Not committed; the owner's voice not yet counted.**

## What was wrong

1. **The second check heard half a word.** The wake model often fires while "Nexus" is still being spoken (18 of 20
   computer-voice calls, 100 ms early in the median, 280 ms at most). The local engine loses the last word when the sound
   stops inside it, and a wake call is only that word. It wrote "Next", "No", "Yeah".
2. **The second reading** used the same cut-off sound and had 0.7 s, while the local engine needs 0.5 to 1.2 s.
3. **A quiet voice** was cut away before the wake model, and was not trimmed for the check.
4. **A score of 0.90 or more woke NEXUS unread** in a quiet room when only the local engine was there. Other words reach that
   score too: 10 of the 15 that were noticed at normal loudness.

## What changed

- `stt.rs`: 0.5 s of silence is added before the local engine reads a wake call (`with_closing_silence`). Commands are untouched.
- `wakeword_oww.rs`: the second reading takes the sound that came later (`later_clip`, 300 to 600 ms) and gets 1.5 s on the
  local engine; the rules after it judge those words. `vad_trim` follows the voice when it is quiet. A running local engine is
  always asked; only when no engine can answer does a sure lone call wake unread.
- `wake_dsp.rs`, `dsp_spec.json`: a third sound chain, `quiet` (gate 0.0007, gain up to 20). `profile_in_use` runs it only
  while a second check reads every call. A stored `wakeDspProfile` of "legacy" was only the old default and now means "auto";
  "original" keeps the old chain.
- `wake_names.rs`: "knexus" counts as a near spelling.

## Measured (Python copy of the chain, computer voices, local engine on port 39217)

| Calls cut where the wake model fires | Name read |
|---|---|
| as sent before | 1 of 29 |
| with the added silence | 27 of 29, about 0.58 s |
| second reading, 560 ms newer sound | 23 of 23, about 0.7 s |

Other words noticed by the wake model: 0 of 29 written as "Nexus" in either reading. The second-reading and other-words rows also
made the sound louder, which the app does not do.

Noticed by the wake model at peak 0.06 / 0.03 / 0.015, 45 calls: old chain 39 / 10 / 0, `quiet` 44 / 43 / 39. Other words passed on
to the second check, of 130: old 6 / 1 / 0, `quiet` 13 / 15 / 13.

## Price

A sure call (0.90 or more) in a quiet room used to wake at once on the local engine. It is now read first: about 0.6 s.

## Tested

`cargo test --lib -- wake stt:: voice_eval::`: 275 passed, 5 ignored. `scripts/test_wake_dsp.py`: 4 passed. Model manifest validated.

Five deliberate breaks (no silence added, old sound for the second reading, old trimming, fine filter without a check, sure calls
unread): each one failed its own test. `ci-local.mjs --fast`: 38 of 45 passed; the other seven stop at import because `vitest`
or Python packages are not installed on this laptop (GitHub installs them).

## Live

**Before, daily copy with change 286, the owner's own voice, 2026-12-27 17:22:** ten calls, one woke. The log shows eight noticed.
One (0.909) woke unread; the other seven (0.694 to 0.911) were refused after "Hey,", "Hey Nixie", "Yes. No.", "Yeah. Hey,", "Okay."
and "Yeah. Okay.".

**After, isolated copy, computer voices, its microphone path, a call only once NEXUS was ready again:**

| | Result |
|---|---|
| "Nexus" / "Hey Nexus" at peak 0.12, 0.03 and 0.015 | 9 of 10 woke, 0.47 to 0.60 s after being noticed, all on the first reading |
| Other words, chosen because they score high (Texas, Netflix, Necklace, Lexus, ...) | 0 of 12 woke; 8 were noticed and refused |

The missed call ("Nexus" at 0.03) was not noticed by the wake model. An earlier run is not counted for calls: they fell into the
time NEXUS still listened after a wake. In it, "Texas" (0.916) woke NEXUS: a compile was slowing the laptop, the check timed out
after 2.5 s, and the older rule lets a sure lone call through then. That can still happen on a busy laptop.

After a wake with no command, NEXUS is busy for about 15 to 20 s (two recordings, then "I didn't hear you, sir").

## Not done

- The full Rust suite.
- The owner's real voice with this change, a real room, and hours of false alarms. Groq's reading of these calls (key refused).
