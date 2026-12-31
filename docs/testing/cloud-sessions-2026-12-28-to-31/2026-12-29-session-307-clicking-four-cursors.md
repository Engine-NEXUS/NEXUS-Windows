# Session 307: clicking, and four cursors

| | UTC | India time |
|---|---|---|
| Began | 2026-12-28 20:49 | 2026-12-29 02:19 |
| First commit, `a07141cc` | 2026-12-28 21:02 | 2026-12-29 02:32 |
| Last commit, `eb2d1ad2` | 2026-12-29 11:41 | 2026-12-29 17:11 |
| Repairs after the retest, `48eb1530` | 2026-12-30 12:26 | 2026-12-30 17:56 |

Branch `claude/307-clicking-four-cursors`, 25 commits. What was built: `docs/changes/307-clicking-and-four-cursors.md` on that branch. All three sessions: [overview](README.md).

Written on 2026-12-31 by session 306 from GitHub's logs, the commits and that note. The rows marked "note" could not be checked in a log.

**In short:** at the end 4,648 program tests passed on Windows and 1 failed (repaired since). The last round of real clicks: 1,003 of 1,007. Four cursors: 360 of 360.
Nothing was run on the owner's laptop or with a voice.

## 1. Program tests, every run on GitHub

| Run started (UTC) | India time | Commit | Windows: passed | failed | skipped | Which | Linux: passed | failed | Which |
|---|---|---|---:|---:|---:|---|---:|---:|---|
| 2026-12-28 21:02 | 12-29 02:32 | `a07141cc` | 4,625 | 1 | 99 | A | 4,575 | 1 | B |
| 2026-12-28 21:25 | 12-29 02:55 | `dde8db81` | 0 | – | – | does not compile | 4,565 | 12 | 12 tests |
| 2026-12-29 05:37 | 12-29 11:07 | `e87a2004` | 0 | – | – | stopped at the unused-code gate | 4,575 | 2 | B, `test_parse_live_new_tab_tolerant_forms` |
| 2026-12-29 05:58 | 12-29 11:28 | `0d48a87e` | 0 | – | – | stopped at the unused-code gate | 4,582 | 1 | B |
| 2026-12-29 06:01 | 12-29 11:31 | `e7dda05a` | 4,631 | 2 | 99 | A, C | 4,582 | 1 | B |
| 2026-12-29 06:13 | 12-29 11:43 | `ca331e56` | 4,643 | 2 | 99 | A, C | 4,594 | 1 | B |
| 2026-12-29 06:18 | 12-29 11:48 | `c76ae1e4` | 4,643 | 2 | 99 | A, C | 4,594 | 1 | B |
| 2026-12-29 06:27 | 12-29 11:57 | `b1a4371e` | 4,645 | 2 | 99 | A, C | 4,596 | 1 | B |
| 2026-12-29 06:37 | 12-29 12:07 | `9013bca9` | 4,645 | 2 | 99 | A, C | 4,596 | 1 | B |
| 2026-12-29 06:40 | 12-29 12:10 | `d2f6a759` | 4,646 | 2 | 99 | A, C | 4,597 | 1 | B |
| 2026-12-29 10:34 | 12-29 16:04 | `f8ae7c68` | 4,648 | 1 | 99 | A | 4,597 | 2 | B, D |
| 2026-12-29 10:42 | 12-29 16:12 | `7c20d8d5` | 4,648 | 1 | 99 | A | 4,598 | 1 | B |
| 2026-12-29 10:49 | 12-29 16:19 | `3a1ab6a0` | 4,648 | 1 | 99 | A | 4,598 | 1 | B |
| 2026-12-29 10:51 | 12-29 16:21 | `9850d6a3` | 4,648 | 1 | 99 | A | 4,598 | 1 | B |
| 2026-12-29 11:00 | 12-29 16:30 | `6527fdb3` | 4,648 | 1 | 99 | A | 4,598 | 1 | B |
| 2026-12-29 11:01 | 12-29 16:31 | `d5877829` | 4,648 | 1 | 99 | A | 4,598 | 1 | B |
| 2026-12-29 11:08 | 12-29 16:38 | `3e4478ae` | 4,648 | 1 | 99 | A | 4,598 | 1 | B |
| 2026-12-29 11:30 | 12-29 17:00 | `c00d8637` | 4,648 | 1 | 99 | A | 4,598 | 1 | B |
| 2026-12-29 11:32 | 12-29 17:02 | `cabffc11` | 4,648 | 1 | 99 | A | 4,598 | 1 | B |
| 2026-12-29 11:34 | 12-29 17:04 | `30aee857` | 4,648 | 1 | 99 | A | 4,598 | 1 | B |
| 2026-12-29 11:41 | 12-29 17:11 | `eb2d1ad2` | 4,648 | 1 | 99 | A | 4,598 | 1 | B |

**The letters:** A = `a_closed_port_is_noticed_at_once`, B = `every_wording_reaches_its_feature`, C = `probe_phrases_reach_the_right_page_through_the_parser`,
D = `what_the_cloud_model_would_see_with_and_without_the_profile`. All four are repaired; see [the overview](README.md#every-failing-test-and-what-became-of-it).
"Skipped" are tests that need a real microphone, a key, the network, a real account or a desktop nobody uses. They were **not run**, so they are not counted as passed.

- `dde8db81`: one type did not fit on Windows, and the new clicking took sentences that belong to others ("open a new tab"): 12 tests failed on Linux. 10 of them passed in
  the next run, the eleventh in `0d48a87e`; B was the old one.
- `e87a2004`, `0d48a87e`: two and four functions were used by nothing. The gate stops there, so **no Windows test ran** on them. Passed from `e7dda05a` on.
- Four commits were pushed together with the next one and have no run of their own: `d3b95a18`, `a1a92feb`, `9d156a2a`, `0aabfd49`.

Other tests on the last commit: screen 1,491 passed, worker 145, voice tools 129, Python 31, desktop control 166 on Windows; 0 failed.

## 2. Real clicks in real windows on GitHub's Windows machine

14 runs, 14,083 clicks, 13,428 right. **Two of them, runs 5 and 7, are missing in the session's own note**, which counts 12.

| Run | Started (UTC) | Commit | Clicks | Right | Wrong | Where, and what then changed |
|---:|---|---|---:|---:|---:|---|
| 1 | 12-29 05:37 | `e87a2004` | 1,009 | 878 | 131 | 72 in Edge, 35 in the form, 10 Settings, 9 Paint, 5 Explorer. Edge only moved the keyboard to an option instead of choosing it |
| 2 | 12-29 05:58 | `0d48a87e` | 1,001 | 932 | 69 | 32 Edge, 27 form, 10 Settings. Settings was not loaded yet; lists that only light up a row |
| 3 | 12-29 06:01 | `e7dda05a` | 1,004 | 919 | 85 | 46 Edge, 32 form, 7 Settings. Nearly the same code as run 2 |
| 4 | 12-29 06:13 | `ca331e56` | 1,002 | 969 | 33 | 31 form: the blue line around the button with the keyboard was taken for a blue button |
| 5 | 12-29 06:18 | `c76ae1e4` | 1,010 | 985 | 25 | 22 form: "choose cash from the payment list" |
| 6 | 12-29 06:26 | `b1a4371e` | 1,010 | 980 | 30 | all form: drop-down lists of older programs were never told of the choice |
| 7 | 12-29 06:37 | `9013bca9` | 1,000 | 963 | 37 | 34 form: the same, before the repair |
| 8 | 12-29 06:40 | `d2f6a759` | 1,007 | **1,003** | 4 | the lists are repaired; "tick over 50" was left |
| 9 | 12-29 10:34 | `f8ae7c68` | 1,001 | 999 | 2 | two pages with doubtful names |
| 10 | 12-29 10:42 | `7c20d8d5` | 1,012 | 1,009 | 3 | the same |
| 11 | 12-29 10:51 | `9850d6a3` | 1,002 | **1,002** | 0 | |
| 12 | 12-29 11:00 | `6527fdb3` | 1,007 | **1,007** | 0 | |
| 13 | 12-29 11:08 | `3e4478ae` | 1,011 | 779 | 232 | all form: a window of the test machine took the front. NEXUS pressed nothing, which was right. The test now fetches its form back |
| 14 | 12-29 11:30 | `c00d8637` | 1,007 | **1,003** | 4 | form 250 of 250 again; 4 in Edge, among them "the second summer link", which is asked about though it is clear |

**So the last run is not perfect:** 4 of 1,007 went wrong, and nothing was changed after it.

## 3. Four cursors on the same machine

| Started (UTC) | Commit | Plans right | In slow programs | What was wrong, and what then changed |
|---|---|---:|---:|---|
| 12-29 05:58 | `0d48a87e` | none, the test stopped at once | | the test page had no button of its own; it got some |
| 12-29 06:01 | `e7dda05a` | 230 of 300 | | a press counted as done when only the keyboard had moved |
| 12-29 06:13 | `ca331e56` | 227 of 300 | | the same |
| 12-29 06:18 | `c76ae1e4` | 38 of 40 | 57 of 60 | nearly gone |
| 12-29 06:26 | `b1a4371e` | stopped after 60 minutes | | a thread let go of its window too late, all others stood still |
| 12-29 06:37 | `9013bca9` | stopped after 60 minutes | | the same |
| 12-29 06:40 | `d2f6a759` | stopped after 60 minutes | | the same |
| 12-29 10:34 | `f8ae7c68` | **40 of 40** | **60 of 60** | repaired |
| 12-29 10:42 | `7c20d8d5` | 40 of 40 | 60 of 60 | |
| 12-29 10:51 | `9850d6a3` | 40 of 40 | 60 of 60 | |
| 12-29 11:00 | `6527fdb3` | 40 of 40 | 60 of 60 | |
| 12-29 11:08 | `3e4478ae` | **300 of 300** | **60 of 60** | the full run |
| 12-29 11:30 | `c00d8637` | 40 of 40 | 60 of 60 | the last run |

**Goal not reached:** four cursors should take half the time of one. They take 0.93 of it in quick programs and 0.77 in slow ones; none of the 72 compared plans of the full
run reached half.

## 4. Simulated windows

| Test | Cases in the last round | First result | Last result | Checked again on 2026-12-30 with new random cases |
|---|---:|---:|---:|---|
| Requests in 253 layouts (note) | 4,000,000 | 80.9 of 100 (made pages), 86.6 (real programs) | 98.98 of 100; wrong press 0.49 | 98.39 of 100 on 999,983 cases, real programs only |
| Two controls fit, it must ask (note) | 100,000 | 96.2 | 98.90 | 98.34 on 99,969 |
| Wordings (note) | 50,000 | 97.4 | 99.8 | |
| Cursor plans (note) | 1,000,000 | 99.95 | no mistake | no mistake in 1,000,000 |
| Layouts kept aside (note) | 300,000 | 97.95 (pages), 95.74 (programs) | 98.05 and 96.04 | 95.99 on 299,974, real programs only |
| Rules broken on purpose (note) | 10 | | all ten noticed | |

## 5. Faults found after the session, on 2026-12-30

| Fault | Repaired in | Tested again |
|---|---|---|
| 307 and 308 did not compile together | `48eb1530` | yes, compiles; tests pass |
| "Open the third link on this page", "just hit okay once", "scroll down till terms and conditions" were not understood | `48eb1530` | yes, as tests |
| "Press reporters were waiting outside" pressed keys; "tick marks on the wall ..." ticked a box | `48eb1530` | yes, as tests |

## 6. Not passed, or not tested

- In the simulation about 0.5 of 100 requests press a wrong control, 1.0 in real programs kept aside.
- **Never run:** the owner's laptop, a voice, Firefox, WhatsApp, Discord, Spotify, Office, more than one screen, programs that run as administrator.
