# 313: Plan: speech to text and clicking to 4.5 stars

Written 2026-12-30. **A plan: only step S1 is built** ([change 314](../changes/314-silence-is-not-a-broken-microphone.md)), and it has not run in the app yet. It goes on from plan [311](311-benson-setup-routine-and-agents-plan.md).

| Area | 16 Dec | Daily NEXUS | New code | Benson | Skydive | Goal |
|---|---:|---:|---:|---:|---:|---:|
| Speech to text | 2.5 | 3 | 3 | 4 | 4.5 | 4.5 |
| Windows and clicking | 2.5 | 3.5 | 3.5 | 4 | 4.5 | 4.5 |

The stars of Benson and Skydive are estimates from their code and their documents; nobody measured them. Speech was at 3.5 until the review of the proof ([change 315](../changes/315-stars-only-with-proof.md)).

**Short answer.** Clicking is close: it needs a live run and three repairs. Speech is far: the best engine that fits understands about
78 of 100 commands (an estimate), the goal is 97. No single engine closes that. It takes names from the screen, a second ear for unclear
speech, and a short question when it is still unclear. 4.5 cannot be promised for speech; the numbers after step 4 will tell.

## What 4 and 4.5 mean

| | 4 stars | 4.5 stars |
|---|---|---|
| Speech | the owner says 100 commands on the laptop: 90 understood, words known within 0.6 s | five people, Indian voices first, near and 2 m away, quiet and with music: 97 of 100 understood, within 0.5 s. Without a key: 92 |
| Clicking | 100 spoken clicks on the laptop: 95 right, nothing wrong pressed without a question | 200 clicks in 15 programs, two people: 97 right, no wrong press that cannot be undone, half of them within 0.7 s after the last word |
| Both | no more than 800 MB for all of NEXUS at rest | the same |

"Understood" also counts when NEXUS asks about the right thing.

## Where speech loses today

| | Found | Proof |
|---|---|---|
| 1 | **The Groq key is refused** (error 401). NEXUS hears only with the engine on the laptop, which gets 11.0 % of the words of Indian speakers wrong | log of 28 to 30 December; note of change 306 |
| 2 | **The microphone was restarted 294 times in three days, and it was never dead.** The noise and echo filter of Windows gives pure silence while nobody speaks near the laptop, and NEXUS took that for a broken driver. Its clock was wrong too: it acted after about 20 seconds instead of 60. Repaired in the code | change 314 |
| 3 | A microphone that really gives nothing was only written to the log. Repaired in the code: the owner is told once | change 314 |
| 4 | Names are lost: 8 to 12 of 100 commands do the right thing with a wrong name, song or number | change 306 |
| 5 | An unclear sentence from Groq is thrown away, and the engine on the laptop never says that it is unsure. There is no second opinion and no question | `stt.rs`, `stt_server.py` |

Row 2 is not the reason for most missed calls: pure silence was only 20 of 2,001 readings. **Open question: does the same filter also swallow the owner's voice?** Test V below answers it.

## Steps for speech

| Step | What | Taken from | Memory | Counts when |
|---|---|---|---|---|
| S0 | **New Groq key.** The owner makes it and enters it in the Command Hub | | 0 | the log shows no 401 |
| S1 | **Built, change 314.** Microphone: after 60 s of pure silence NEXUS listens for half a second without the filter. Room heard: no restart. Muted or dead: the owner is told once. Still to do: run it in the test copy, also with a muted and an unplugged microphone | own | 0 | one normal day with at most 5 restarts |
| S2 | Join session 306 when it has finished. Its code fits onto this branch; only the licence table collides (tried on 30 December) | branch `claude/306-speech-to-text` | 0 | all tests |
| S3 | Parakeet Ultra: 5.7 % instead of 11.0 % of the words of Indian speakers wrong. Run it inside NEXUS instead of in Python | [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) 2.0.4, Apache-2.0, has an official Rust package; the way of using it from Benson's `SherpaParakeetStt.cs` (quiet speech made louder, silence at the end) | to be measured; without Python probably less than today's 372 MB | 100 sentences on the laptop, old and new engine side by side |
| S4 | **One place for names.** NEXUS already compares by sound, but separately for programs, buttons, songs and projects (`sound_match.rs`); contacts come with 306. New: all of them at once, also open windows, with a rule which kind wins. One clear winner is taken, two are asked | Benson `NameMatcher.cs` and its tests | none | names right: 95 of 100 |
| S5 | **Second ear:** clear sentences stay on the laptop. Only an unclear one also goes to Groq, and never in privacy mode. Still unclear: "Did you mean ...?" | the idea of Benson's Hybrid mode | none | 97 of 100, at most 5 questions |
| S6 | A sentence that goes on after a pause belongs to the command: heard again as one, as long as nothing was done yet | Benson `CommandJoining.cs` | none | 20 sentences with a pause of 1 s |
| S7 | Talking over NEXUS: its own voice is taken out of the microphone, "stop" works at once | Benson `Audio/TalkOver/` (nine files, no model) | small | 19 of 20 "stop", no stop by its own voice |

### Test V: does the Windows filter swallow the owner's voice?

Only the owner can answer it: sounds played by the laptop are removed by the echo filter on purpose. About 15 minutes.

1. A small recorder opens the microphone twice at the same moment: the normal path, and the path without the filter.
2. The owner says "Nexus" 20 times and 20 everyday commands: half at the desk, half from about 2 m, some of them quietly.
3. Both recordings of each sentence go through the same wake word model and the same speech engine. The recordings stay on the laptop.
4. Counted for each path: calls noticed, words wrong, commands understood, and how often the beginning of a word is missing.

| Result | What follows |
|---|---|
| Equal, at most 1 call and 1 command apart | the filter stays, look for missed calls elsewhere |
| Without the filter at least 3 calls or 3 commands better | use that path, with a filter for low rumble (98 % of its energy is under 300 Hz) and new loudness limits, then repeat the test |
| In between | 20 more of each before deciding |

This test comes before S3: a better engine cannot hear what the filter has removed.

**If 97 is not reached after S5:** train Parakeet further on Indian English, on a rented machine with a graphics card. Allowed by
the licences of the model (CC BY 4.0) and of Common Voice (CC0), not with SLURP. It costs money, so the owner decides then.

Not taken: Benson's small engine Earlybird (24.6 % of the words of Indian speakers wrong) and Parakeet unified (888 MB).

Telugu and Hindi sentences need Groq: Parakeet Ultra is used for English only.

## Where clicking loses today

It is good in tests: 1,003 of 1,007 real clicks right on GitHub's Windows machine. Missing:

| | Found | Proof |
|---|---|---|
| 1 | Never done with a voice on the laptop | change 307 |
| 2 | Never tried: Firefox, WhatsApp, Discord, Office, more than one screen | change 307 |
| 3 | Weakest: a misheard name (97.3), "beside" (97.2), counting (98.4 of 100) | change 307 |
| 4 | Programs that name nothing are read from the picture; this was never run live | change 307 |
| 5 | A clock or a download that moves by itself can look like a press that worked | change 307 |
| 6 | The window is only read after the sentence is over | `click_run.rs` |

## Steps for clicking

| Step | What | Taken from | Counts when |
|---|---|---|---|
| C1 | **100 spoken clicks on the laptop**, in harmless windows, about 20 minutes with the owner. Every miss becomes a test | own | 95 right: **4 stars** |
| C2 | Firefox, WhatsApp, Discord, Word, Excel, two screens, enlarged text. Nothing is sent. Spotify is left out, as the owner wishes | own test forms | 95 of 100 in each |
| C3 | Misheard names: today they are compared by sound and nearly always asked about. With S4: a clear winner is pressed at once when the press costs nothing | Benson `NameMatcher.cs` | 99 of 100 |
| C4 | Reading from the picture: a word that stands alone is a button, one in a sentence is not. If there is no word, one enlarged piece of the screen goes to the AI for pictures | Benson `OnScreenLabelSearch.cs`, `VisionMath.cs`; Windows reads the words itself, no model | 90 of 100 on icons and pictures |
| C5 | "Did it work?" looks at the place that was pressed, not at the whole window | Benson `ScreenPrint.cs` | no false "done" in 200 |
| C6 | Get ready while the owner speaks: read the window and look for the button from the first words on. Press only after the last word | Benson `EarlyOpen.cs` | half within 0.7 s |
| C7 | Word and Excel through their own commands instead of clicks | [UFO](https://github.com/microsoft/UFO) by Microsoft, MIT | 20 usual tasks |

C4 needs the Gemini key, which is missing today. Without it only the part with words works.

Not taken: AI models that find buttons in pictures. They are too large for the memory limit. Skydive is closed, so there is nothing to copy; only what it does can be compared.
What stays impossible: pressing in programs that run as administrator.

## Order

1. **S0** (the owner, some minutes), the live run of **S1**, and **test V**.
2. **C1**, together with the live run of plan 311. One test copy, one sitting.
3. **S2, S3**, when 306 has finished. The model is a download of 410 MB, which the owner starts.
4. **S4 with C3**: one part, helps both.
5. **S5, S6**, then the count with five people.
6. **C2, C4, C5, C6**, then the 200 clicks.
7. **S7, C7**.

After each step: all tests, the memory before and after, a live run in the test copy, then the daily copy when the owner says so. A step that brings nothing is taken out again.

| After | Speech | Clicking |
|---|---:|---:|
| 1 to 2 | 3 to 3.5 | 4 |
| 3 | 4 | 4 |
| 4 to 5 | 4 to 4.5 | 4 |
| 6 | the same | 4.5 |

These stars are expectations. They are only written into the ratings after the live runs.

## Licences

Benson MIT, sherpa-onnx Apache-2.0, UFO MIT (checked on GitHub on 30 December). Parakeet CC BY 4.0: NVIDIA must be named. Each copied file gets its row in `THIRD_PARTY_NOTICES.md`.
