# 305: Three cloud sessions: speech, clicking, larger tasks (plan, 2026-12-29)

**Decided by the owner on 2026-12-29:** first the three areas where OpenAI's Skydive has 4.5 of 5, except the wake word. Three cloud sessions at the same time, Opus 5.6 at
medium effort. Testing every case and repairing what it finds matters more than building much.

Comparison: [NEXUS and its rivals](../research/nexus-and-its-rivals-2026-12-28.md). Setup, and watch and repeat, come next (end of this file).

| Area | NEXUS now | Skydive | Best open project that may be copied |
|---|---:|---:|---|
| Speech to text on this kind of laptop | 3.5 | 4.5 | Benson 4 |
| Windows, apps and clicking | 3.5 | 4.5 | Benson 4, opensky 4 |
| Larger tasks in several steps | 1.5 | 4.5 | Benson 4, opensky 4 |

## What 4.5 means here

A star is only given for what was measured. Automatic tests alone give at most 3; 4 and more need a run on the owner's laptop. So **no cloud session can award itself 4.5.** It can bring the
work to the point where the live run is likely to pass. These are the numbers to reach:

| Area | 4.5 when |
|---|---|
| Speech | on real Indian voices never used for repairs: 97 of 100 commands understood, words ready within 0.5 s after the end of speech, at most 700 MB in use, without a key |
| Clicking | in ordinary programs: 97 of 100 spoken clicks hit the right control or rightly ask which one; 0 risky presses without a yes; middle time under 0.3 s |
| Larger tasks | 45 of 50 set tasks finished and really done with a real model; 0 false "done"; 0 risky steps without a yes |

## What may be copied

Read on 2026-12-29.

| Project | Commit | Licence | Copy? |
|---|---|---|---|
| [Benson](https://github.com/kenveroworks/benson) | `164366f` | MIT | yes; C#, translated to Rust, its tests are the guide |
| [opensky](https://github.com/saadkamal/opensky) | `84ee4f2` | MIT | yes; JavaScript, translated |
| [DeskDive](https://github.com/lymvista/DeskDive) | `50ff35c` | MIT or Apache-2.0 | yes; Rust, nearly as it is |
| [freefall](https://github.com/walidboulanouar/freefall) | `9c899c0` | MIT | yes; since version 0.3.0 with a Windows preview in Rust (`clients/windows`, 11,783 lines) |
| [agent-desktop](https://github.com/vercel-labs/agent-desktop) | `433a9ca` | Apache-2.0 | yes; Rust, Windows, Mac and Linux |
| [bungeejump](https://github.com/yemcube/bungeejump), [OpenUltron](https://github.com/codeWithNitish01/OpenUltron) | | Apache-2.0 | yes |
| JARVIS (ankitjha67), Jarvis (isair), Pillow, Skydive | | none given, non-commercial, source available, closed | **no.** Ideas only |

Every copied part gets a row in `THIRD_PARTY_NOTICES.md`.

## Rules for all three

1. **Start:** `git fetch origin && git switch -c <own branch> origin/integrate/300-301-302`. Not from `main`: it lacks changes 282 to 304.
2. Read `AGENTS.md`, `docs/history/handover-2026-12-29.md` and this file. Then work on your own part only.
3. **The loop:** measure first and write the number down; collect every failure; group them by cause; repair the largest cause; run everything again. Repeat until the numbers
   above are reached or three rounds in a row bring nothing. Every repaired case stays as a test.
4. **Keep 20 % of the data aside**, never look at it for repairs, and report its **first** result. Say clearly what is simulated.
5. **Real Windows counts, not only Linux.** A run on Linux hid a fault in 300. Use GitHub's Windows machine: extend `.github/workflows/desktop-live-windows.yml` with your own test step and start it with
   `gh workflow run`, or let the workflow run on pushes to your branch. All other checks green too, Windows included.
6. Touch only your own files. In `orchestrator.rs`, `intent_parser.rs` and `lib.rs` only one short call each, so the three can be joined afterwards.
7. Push only your own branch. No pull request, no merge, no release, nothing on `main`.
8. No key, no private name, no recording of the owner. Test data and candidate models may be loaded onto the cloud machine if their licence allows it. **Not** into git, and a new model does
   not go into NEXUS without the owner's yes.
9. Save tokens: no helper agents, short output from long runs (write to a file, print the summary), no reading of whole large files.
10. Commit and push after every round, so nothing is lost. Finish with a change note `docs/changes/<number>-<name>.md`: what was wrong, what changed, tested, **not** tested.

## Session 1: speech to text (change 306)

**Today:** through Groq 5.5 % of the words are wrong on the owner's voice. The engine on the laptop (Moonshine small streaming) has 28.7 %, and Groq's free plan ends after 100 requests a day. The laptop engine needs
about 0.4 to 0.6 s in tests; the daily log of 28 December also shows 2.0 and 4.2 s.

- Compare engines that run on a laptop processor, on real Indian English first, then other accents: today's Moonshine, Parakeet v2 and v3, Benson's Earlybird, a streaming Zipformer for Indian English, Whisper small. Words wrong,
  commands right, time, memory.
- Commands: use what NEXUS knows (commands, app names, the user's own names) to choose between similar-sounding results. Guides: Benson `SoundMatch.cs`, `NameMatcher.cs`, `CommandJoining.cs`, `NumbersInWords.cs`;
  opensky `speech.js`. Steps 3 and 4 of [plan 269](269-simple-commands-under-one-second-plan.md).
- Find what can make one command take 2 to 4 s (engine asleep, a wake check in front, long silence) and remove it.
- Training: only where a small model can really be trained on that machine; say so if not.
- **Own files:** `stt*.rs`, `early_words.rs`, `lazy_stt.rs`, `sound_match.rs`, `vocabulary.rs`, `rephrase/heard.rs`, `src-tauri/resources/server/stt_server.py` and its copy, `scripts/dictation-bench/`.

| Test | Amount |
|---|---:|
| Real recordings from open collections (for example Svarah, FLEURS, Speech Commands; check each licence) | 20,000 |
| Commands in computer voices, many accents, with room noise | 20,000 |
| Commands as text with the mistakes the engines really make, learned from the clips above | 4,000,000 |
| Sentences that are no command and must stay none | 200,000 |

## Session 2: windows, apps and clicking (change 307)

**Today:** 26 of 26 presses right in NEXUS's own test window, 30 of 32 "where is" questions in five programs. Buttons in ordinary programs and "click 12" were hardly tried.

- Read any window completely: names, state, menus, date boxes, tables, labels beside a box, text by recognition when a program names nothing. Guides: Benson `Accessibility/` (762 lines `ControlTree.cs`, plus dates, menus, sheets),
  `TargetResolver.cs`, `WindowSwitch.cs`, `WindowArranger.cs`; freefall `clients/windows`; DeskDive `src/desktop/win32`.
- Choose the control from the sentence: "the blue button next to search", "the second reply", "that one below". When two fit, ask.
- After each press look whether it had an effect. Press by the program's own way first, the mouse only as the second way.
- Double click, right click, drag, scroll to something, tick a box, choose in a list, fill a box.
- **Four cursors that work together**, the owner's idea: [plan 309](309-four-cursors-plan.md). After the points above, with its own tests.
- **Own files:** new `control_tree.rs` and `click_target.rs`, `desktop_native.rs`, `desktop_control.rs`, `ghost_locate.rs`, `screen_numbers.rs`, `screen_point.rs`, `window_actions.rs`, `live/commands/`, new `hands.rs`,
  new `frontend/src/stage/HandCursors.tsx` with its model and test.

| Test | Amount |
|---|---:|
| Simulated windows built from control lists read from real programs, each with a spoken request | 4,000,000 |
| Click and window requests in many wordings | 50,000 |
| Real clicks on GitHub's Windows machine: Notepad, Explorer, Calculator, Settings, Paint, Edge with test pages, an own form | 1,000 |
| Requests with two fitting controls: must ask | 100,000 |

## Session 3: larger tasks (change 308)

**Today:** the loop of [302](../changes/302-larger-tasks-core.md) is built and simulated 2,000,000 times, but nothing calls it.

- Build the three missing sides: the Windows side (look, act, stop), the model side through `thinker.rs`, and the yes. The note of 302 says how.
- The owner's mouse **and** keyboard stop it. `ghost_guard.rs` sees only the mouse today.
- **Ask back when the request is unclear.** iCode Dive went from 36 to 44 of 48 tasks with this alone.
- Know when it is done, and carry values between programs. Guides: Benson `DoneGate.cs`, `EndCheck.cs`, `CompletionCheck.cs`, `TaskGoal.cs`, `StepStory.cs`; opensky `workflows.js`; DeskDive `control/`.
- Read controls through `desktop_native::ui_automation()` in the new file; session 2 improves the reading and the two are joined later.
- **Several steps in one answer** of the AI, each saying which steps must be finished first (`Step` in [plan 309](309-four-cursors-plan.md)). Run them one after another here; the four cursors come from session 2.
- Behind a setting, off until the live run.
- **Own files:** `task_loop.rs`, `task_loop/`, new `task_desktop.rs` and `task_model.rs`, `ghost_guard.rs`, `tests/larger_tasks/`.

| Test | Amount |
|---|---:|
| Simulated tasks in the simulator of 302 | 3,000,000 |
| Simulated tasks in a **second**, separately written simulator, from control lists of real programs | 1,000,000 |
| Real tasks on GitHub's Windows machine with a scripted model | 200 |
| Rules broken on purpose | all noticed |

**Gap:** the cloud has no AI key, so the model is scripted there. How good a real model is can only be measured with a key, on the laptop.

## Afterwards, on the laptop

1. Join the three, all tests in one go.
2. Live in the test copy: 100 spoken commands by the owner, 100 clicks in the owner's programs, 50 set tasks with a real model.
3. Rebuild the daily NEXUS when the owner agrees. New rating.

If all three reach 4.5 the average of the 13 areas rises from 3.2 to about 3.6.

Large amounts of test data find rare faults in the rules. They do not replace a real voice and a real screen: 300 passed 9,918 sentences and still opened the wrong settings page on Windows.

## Next, after these three

| What | From | Why |
|---|---|---|
| Setup for a new user (2 stars): one download, no Python, first command without a key | Benson `OnboardingWindow.cs`, `Updates/`; opensky `setup.js` | second weakest area; nobody can use the rest without it |
| "Tell me when the download is done", "every weekday at 9 open Slack", "when I say good morning, open Mail" | Benson `Watching/`, `LocalScheduler.cs`, `VoiceShortcuts.cs` | NEXUS cannot do these |
| Wake word, plan [270](270-wake-word-that-answers-plan.md) | | needs 40 calls by the owner |
