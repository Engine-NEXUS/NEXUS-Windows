# Session 306: speech to text without a key

| | UTC | India time |
|---|---|---|
| Began | 2026-12-28 20:49 | 2026-12-29 02:19 |
| First commit, `3ebf8228` | 2026-12-28 21:20 | 2026-12-29 02:50 |
| Last commit of the work, `41ddcf10` | 2026-12-29 19:05 | 2026-12-30 00:35 |
| Repairs of today, `28016eae` | 2026-12-31 08:52 | 2026-12-31 14:22 |

Branch `claude/306-speech-to-text`, 14 commits and today's repairs. What was built: [change 306](../../changes/306-speech-to-text-without-a-key.md). Today's
repairs: [change 316](../../changes/316-every-failing-test-repaired.md). All three sessions: [overview](README.md).

**In short:** at the end of the work 4,636 program tests passed on Windows and 1 failed. That one is repaired: since 2026-12-31 09:26 UTC it is 4,661 passed and 0 failed. The goal of 97 of 100 commands
is **not** reached. Nothing was run on the owner's laptop.

## 1. Program tests, every run on GitHub

| Run started (UTC) | India time | Commit | Windows: passed | failed | skipped | Which | Linux: passed | failed | Which |
|---|---|---|---:|---:|---:|---|---:|---:|---|
| 2026-12-28 21:21 | 12-29 02:51 | `3ebf8228` | 4,625 | 1 | 100 | A | 4,575 | 1 | B |
| 2026-12-29 05:39 | 12-29 11:09 | `75d8651f` | 4,624 | 1 | 100 | A | 4,574 | 1 | B |
| 2026-12-29 06:22 | 12-29 11:52 | `d9c55b5b` | 4,630 | 2 | 100 | A, C | 4,581 | 1 | B |
| 2026-12-29 10:30 | 12-29 16:00 | `40592326` | 4,630 | 2 | 100 | A, C | 4,581 | 1 | B |
| 2026-12-29 10:53 | 12-29 16:23 | `a1309c1f` | 4,631 | 2 | 100 | A, C | 4,582 | 1 | B |
| 2026-12-29 10:59 | 12-29 16:29 | `a065b1a7` | 4,631 | 2 | 100 | A, C | 4,582 | 1 | B |
| 2026-12-29 11:51 | 12-29 17:21 | `2d06a0aa` | 4,631 | 2 | 100 | A, C | 4,582 | 1 | B |
| 2026-12-29 12:15 | 12-29 17:45 | `d98ff370` | 4,632 | 2 | 100 | A, C | 4,583 | 1 | B |
| 2026-12-29 13:05 | 12-29 18:35 | `c920fa23` | 4,632 | 2 | 100 | A, C | 4,583 | 1 | B |
| 2026-12-29 13:47 | 12-29 19:17 | `7a2ce3ce` | 4,632 | 2 | 100 | A, C | 4,583 | 1 | B |
| 2026-12-29 14:38 | 12-29 20:08 | `df5d1017` | 4,632 | 2 | 100 | A, C | 4,583 | 1 | B |
| 2026-12-29 15:23 | 12-29 20:53 | `f6c4d821` | 4,632 | 2 | 100 | A, C | 4,583 | 1 | B |
| 2026-12-29 15:39 | 12-29 21:09 | `a9e7f176` | 4,634 | 1 | 100 | A | 4,584 | 1 | B |
| 2026-12-29 19:05 | 12-30 00:35 | `41ddcf10` | 4,636 | 1 | 100 | A | 4,586 | 1 | B |
| 2026-12-31 08:52 | 12-31 14:22 | `28016eae` | **4,661** | **0** | 107 | | **4,611** | **0** | |

**The letters:** A = `a_closed_port_is_noticed_at_once`, B = `every_wording_reaches_its_feature`, C = `probe_phrases_reach_the_right_page_through_the_parser`,
D = `what_the_cloud_model_would_see_with_and_without_the_profile`. All four are repaired; see [the overview](README.md#every-failing-test-and-what-became-of-it).
"Skipped" are tests that need a real microphone, a key, the network, a real account or a desktop nobody uses. They were **not run**, so they are not counted as passed.

Fault C was made by this session in `d9c55b5b`. Ten runs in a row showed it, and it was noticed only at the end, because the job was red anyway from fault A.

Other tests on the last commit `41ddcf10`, all on GitHub:

| Tests | Passed | Failed |
|---|---:|---:|
| Screen (settings, orb, panels) | 1,485 | 0 |
| Its helper scripts | 30 | 0 |
| Worker | 145 | 0 |
| Voice tools, with the 9 new ones of the speech server | 138 | 0 |
| Python helpers | 31 | 0 |
| Desktop control on its own, Windows / Linux | 166 / 164 | 0 |

## 2. Measurements: how much is understood

These are not pass or fail. "Right" means NEXUS does what the spoken sentence asks for, or asks about the right thing.

**Rounds of repair**

| Round | Cases | First result | After the repair | What was put right |
|---|---:|---:|---:|---|
| 1 | 200,000 text commands with real Indian mistakes | 70.6 % | 72.0 % | commands by their sound, percent, doubled words, big numbers |
| 1 | 200,000 ordinary sentences that must do nothing | 141 of the first 20,000 did something | 0 of 200,000 | "the ghost story", "in the end", "the stop near the temple" |
| 2 | 200,000 text commands | 72.0 % | 73.7 % | one wrong word in a timer, alarm or pull request |
| 3 | 14,992 commands by computer voices | 27.6 % | 32.9 % | "six arm", "file explore", contacts in another spelling |
| 4 | 200,000 text commands | 73.7 % | 73.8 % | "turn of the music", "show poell request" |
| 5 | 622 real recordings, Parakeet Ultra | 65.3 % | 66.9 % | "530" as a time, "8 a m" |
| 6 | 135 real recordings | 63.7 % | 63.7 % | nothing: 36 mistakes, each a different one |
| 7 | 141 mistakes of seven other engines | 0 | 6 | "Stop. Stop.", "weather reports" |

**Final round, on data never used for a repair.** Before = without this change.

| Data | Cases | Before | After |
|---|---:|---:|---:|
| Real people, commands, today's engine (Moonshine) | 407 | 48.9 % | 50.9 % |
| the same, Parakeet 110m | 407 | 50.9 % | 52.1 % |
| the same, Parakeet Ultra | 407 | 59.1 % | 61.2 % |
| of these Indian speakers, Ultra | 10 | 5 of 10 | 7 of 10 |
| Real people, ordinary speech that must do nothing, Moonshine / 110m / Ultra | 4,154 | 97.5 / 98.0 / 98.4 % | the same |
| Computer voices, 110m / Ultra | 3,984 | 28.6 / 37.8 % | 33.8 / 43.1 % |
| Computer voices, new sentences, 110m / Ultra | 2,387 | 17.6 / 24.3 % | 20.7 / 27.4 % |
| Text commands with the mistakes of real Indian voices | 2,000,000 | 75.1 % | 77.7 % |
| Text commands with the mistakes of all voices | 2,000,000 | 61.8 % | 66.9 % |
| Ordinary sentences that must do nothing | 200,000 | 100 % | 100 % |

**Words heard wrong**, 4,561 real recordings that were kept aside (lower is better):

| Engine | All | Indian speakers |
|---|---:|---:|
| Moonshine medium (the default) | 15.3 % | 11.6 % |
| Parakeet 110m | 12.1 % | 9.1 % |
| Parakeet Ultra (can be chosen) | 9.4 % | 6.3 % |

**Parakeet Ultra with the real speech server, on Linux:** 90 of 90 recordings gave the words measured before, 40 of 40 when sent in pieces, 40 of 40 with four at
once. Moonshine answers as before in 28 of 28.

## 3. Faults: found, repaired, tested again

| Fault | Found by | Repaired in | Tested again |
|---|---|---|---|
| "Open mic settings", "open apps settings", "open power settings" opened NEXUS's own settings | Windows run of `d9c55b5b` | `a9e7f176` | passes on Windows since then; a new test runs everywhere; the final round was run again |
| Ultra gave other words for 30 of 150 recordings that ended without silence | comparison with the measurement | `41ddcf10` | 90 of 90 the same |
| Ultra heard "OH" from a muted microphone | test with pure silence | `41ddcf10` | empty, as it should be |
| Captions and the command used the engine at the same time: 2 to 6 of 8 commands changed or empty | eight commands at once | `75d8651f` | one reading at a time; the same words each time |
| The engine was stopped after 60 s, the next command waited 2.7 to 5 s | reading the code, then measured | `75d8651f` | it stays loaded; not measured on the laptop |
| A sentence corrected by its sound lost timers, alarms and pull requests | round 2 | `40592326` | 72.0 → 73.7 % |
| "Kartik" did not find the saved Karthik | round 3 | `a1309c1f` | found; a wider limit was tried and refused, it mixed up names |
| "An alarm for 530", "8 a m" gave no time | round 5 | `d98ff370` | passes |
| "Stop. Stop." did nothing | round 7 | `c920fa23` | passes |
| One test line of mine expected a wrong inner mark for "6:15 am" | round 5 | `d98ff370` | the test was wrong, not NEXUS; corrected |
| "Open github desktop", "page up", "page down", "read my messages from the family group" were not understood | listed as open in change 306 | `28016eae`, today | pass, with sentences around them that must do nothing |
| Of two apps that fit a word equally well one was opened at random after each start | listed as open in change 306 | `28016eae`, today | asks which one, the same question 20 times out of 20 |

Every repaired sentence stays as a test in `src-tauri/src/heard_commands/heard.txt`, `ordinary.txt` or `src-tauri/tests/fixtures/wordings/`.

**A correction:** change 306 said that "open desktop" picks GitHub Desktop or Docker Desktop at random. The whole sentence shows the desktop, and did so
before. The random choice was real, but only for other words that are part of two names.

## 4. Not passed, or not tested

- **97 of 100 is not reached.** Best estimate for real Indian voices: 78 of 100, from text commands with real mistakes. Only 10 recordings of Indian speakers giving
  commands could be kept aside, far too few for a firm number.
- 8 to 12 of 100 commands do the right thing with a wrong name, song or number.
- Parakeet 110m writes "ten am" as "tanum"; not repaired.
- **Never run:** a microphone, the owner's laptop, Parakeet Ultra on Windows (package, download, change of the engine).
- Ultra needs 730 to 805 MB; the limit was 700.
