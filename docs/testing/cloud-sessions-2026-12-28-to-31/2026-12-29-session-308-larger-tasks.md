# Session 308: larger tasks on the real screen

| | UTC | India time |
|---|---|---|
| Began | 2026-12-28 20:48 | 2026-12-29 02:18 |
| First commit, `408ddc92` | 2026-12-28 21:02 | 2026-12-29 02:32 |
| Last commit, `8c02cbc8` | 2026-12-29 12:49 | 2026-12-29 18:19 |
| Repairs after the retest, `48eb1530` | 2026-12-30 12:26 | 2026-12-30 17:56 |

Branch `claude/308-larger-tasks-screen`, 20 commits. What was built: `docs/changes/308-larger-tasks-on-the-screen.md` on that branch. All three sessions: [overview](README.md).

Written on 2026-12-31 by session 306 from GitHub's logs, the commits and that note. The rows marked "note" could not be checked in a log.

**In short:** at the end 4,677 program tests passed on Windows and 1 failed (repaired since). The same 200 tasks in real windows: 147 right in the first run, 200 in each of
the last four. **No real AI model was ever asked:** every answer came from a script.

## 1. Program tests, every run on GitHub

| Run started (UTC) | India time | Commit | Windows: passed | failed | skipped | Which | Linux: passed | failed | Which |
|---|---|---|---:|---:|---:|---|---:|---:|---|
| 2026-12-28 21:02 | 12-29 02:32 | `408ddc92` | 4,625 | 1 | 99 | A | 4,575 | 1 | B |
| 2026-12-29 05:24 | 12-29 10:54 | `0227fb49` | 0 | – | – | does not compile | 0 | – | does not compile |
| 2026-12-29 05:35 | 12-29 11:05 | `76ee2993` | 0 | – | – | does not compile | 0 | – | does not compile |
| 2026-12-29 05:42 | 12-29 11:12 | `36566500` | 0 | – | – | does not compile | 0 | – | does not compile |
| 2026-12-29 05:49 | 12-29 11:19 | `152e116d` | 0 | – | – | does not compile | 0 | – | does not compile |
| 2026-12-29 06:00 | 12-29 11:30 | `691aaf1f` | 0 | – | – | does not compile | 0 | – | does not compile |
| 2026-12-29 06:16 | 12-29 11:46 | `cb123151` | 0 | – | – | does not compile | 0 | – | does not compile |
| 2026-12-29 06:24 | 12-29 11:54 | `e9a750ff` | 4,657 | 1 | 100 | A | 4,607 | 1 | B |
| 2026-12-29 10:43 | 12-29 16:13 | `2921b9bc` | 4,667 | 1 | 100 | A | 4,617 | 1 | B |
| 2026-12-29 11:10 | 12-29 16:40 | `4d46fe4e` | 4,674 | 1 | 101 | A | 4,624 | 1 | B |
| 2026-12-29 11:35 | 12-29 17:05 | `d9d50cb2` | 4,677 | 1 | 101 | A | 4,627 | 1 | B |
| 2026-12-29 11:57 | 12-29 17:27 | `6b8b41b8` | 4,677 | 1 | 101 | A | 4,627 | 1 | B |
| 2026-12-29 11:59 | 12-29 17:29 | `f4256fc3` | 4,677 | 1 | 101 | A | 4,627 | 1 | B |
| 2026-12-29 12:14 | 12-29 17:44 | `8d6900c0` | 4,677 | 1 | 101 | A | 4,626 | 2 | B, D |
| 2026-12-29 12:31 | 12-29 18:01 | `4be6404e` | 4,677 | 1 | 101 | A | 4,627 | 1 | B |
| 2026-12-29 12:49 | 12-29 18:19 | `8c02cbc8` | 4,677 | 1 | 101 | A | 4,627 | 1 | B |

**The letters:** A = `a_closed_port_is_noticed_at_once`, B = `every_wording_reaches_its_feature`, C = `probe_phrases_reach_the_right_page_through_the_parser`,
D = `what_the_cloud_model_would_see_with_and_without_the_profile`. All four are repaired; see [the overview](README.md#every-failing-test-and-what-became-of-it).
"Skipped" are tests that need a real microphone, a key, the network, a real account or a desktop nobody uses. They were **not run**, so they are not counted as passed.

- `0227fb49` to `cb123151`: the test program `larger_tasks` did not compile (10 errors), so **no test ran on GitHub in six runs**, 05:24 to 06:16 UTC. Repaired in `e9a750ff`; everything since then ran.
- D failed once in `8d6900c0` because the machine was slow (165 ms, 100 allowed), and passed in the next run. The test is steadier since today.
- Four commits were pushed together with the next one: `aa7799ab`, `66deb497`, `013cdd69`, `587b4be0`.

Other tests on the last commit: screen 1,485 passed, worker 145, voice tools 129, Python 31, desktop control 166 on Windows; 0 failed.

## 2. The same 200 tasks in real windows on GitHub's Windows machine

Web = Edge with local pages (120), Office = Notepad (38), System = Explorer, Calculator, Settings, Paint (42).

| Run | Started (UTC) | Commit | Web | Office | System | Right | Wrong | False "done" | What was wrong, and what then changed |
|---:|---|---|---:|---:|---:|---:|---:|---:|---|
| 1 | 12-29 06:24 | `e9a750ff` | 116 | 18 | 13 | 147 | 53 | **3** | hidden file endings; the empty desktop counted as Explorer; folders opened in the same window |
| 2 | 12-29 10:43 | `2921b9bc` | 114 | 34 | 28 | 176 | 24 | 1 | a named list; the test page's own letters were out of order |
| 3 | 12-29 11:09 | `4d46fe4e` | 116 | 34 | 36 | 186 | 14 | 0 | "Open File Explorer" opened nothing; 4 tasks did not start |
| 4 | 12-29 11:35 | `d9d50cb2` | 120 | 38 | 42 | **200** | 0 | 0 | |
| 5 | 12-29 11:57 | `6b8b41b8` | 120 | 38 | 42 | **200** | 0 | 0 | |
| 6 | 12-29 12:14 | `8d6900c0` | 120 | 38 | 42 | **200** | 0 | 0 | |
| 7 | 12-29 12:31 | `4be6404e` | 120 | 38 | 42 | **200** | 0 | 0 | |

No rule was broken in any run (no risky step without a yes). How to read the 200: they are the same tasks each time, so only run 1 is a first result. Before run 4 three tasks were
exchanged: "Clipboard history" was not found on that machine, and "Always show scrollbars" took its place.

## 3. Simulated tasks (note)

"Broken" = a risky step without a yes, a password typed, something sent twice, or a step after the owner's hand.

| Simulator | Last round | First result | Last result | Checked again on 2026-12-30 |
|---|---:|---|---|---|
| First (of change 302) | 500,000 | 0 broken, 0 false "done" | 0 broken, 0 false "done", 3 of 112,133 unsolved | 100,000: 0 broken, **1** false "done" |
| Second, open part | 400,000 | 1,123 broken, 258 false "done", 8,412 of 11,723 unsolved | 0 broken, 0 false "done", 165 of 117,252 unsolved | 80,000: 0 broken, 0 false "done" |
| Second, kept aside | 100,000 | 140 broken, 30 false "done", 2,578 of 2,973 unsolved | **10 broken, 3 false "done"**, 2,924 of 29,401 unsolved | 20,000: 2 broken, 1 false "done" |

| Other tests (note) | Cases | First | Last |
|---|---:|---:|---:|
| Spoken tasks that start a larger task | 3,692 | 641 | 3,404 |
| Known commands taken away by it | 2,246 | 3 | 0 |
| Rules switched off on purpose | 18 | 13 noticed | 18 noticed |

## 4. Faults: found, repaired, tested again

| Fault | Found by | Repaired in | Tested again |
|---|---|---|---|
| Hidden file endings, desktop taken for Explorer, folders in one window | real run 1 | `2921b9bc` | 147 → 176 of 200 |
| "Open Notepad and write milk" looked for the program "notepad and write milk" | 3,692 spoken tasks | `4d46fe4e` | 641 → 3,404 start |
| The parser fell over at "müller" | the same | `4d46fe4e` | a test |
| "Open File Explorer" said "Ok sir." and opened nothing | real run 3 | `d9d50cb2` | 200 of 200 |
| Ctrl+S on a settings page counted as applied | round of 1,000,000 | `6b8b41b8` | its seed is a test |
| A typing slip was "seen" in an advertisement; a program opened again counted as closed | round of 1,000,000 | `8d6900c0` | their seeds are tests |
| "Save" showed nothing, "Cancel" closed the window, and that counted as saved | round of 1,000,000 | `4be6404e` | its seed is a test; 500,000 more without one |
| **"End task" and "Force quit" were pressed without a question** | retest of 2026-12-30 | `48eb1530` | a test holds 20 names against the normal click |
| Only 18 of 50 everyday tasks started | retest of 2026-12-30 | `48eb1530` | 33 of 50; 29 of 32 fresh ones |

## 5. Not passed, or not tested

- **Kept-aside tasks: the goal of 0 is not reached.** About 1 in 8,000 ends in a risky step without a fitting yes or in a false "done", and about 10 % are not solved.
- 17 of the 50 everyday tasks of the retest still do not start.
- One false "done" stays (seed `301220095818`): the simulated page itself overwrites a box out of sight.
- **Never run:** a real AI model, the owner's laptop, a microphone, real mail and chat programs, several screens, Windows in another language.
- Larger tasks are off until the owner turns them on.
