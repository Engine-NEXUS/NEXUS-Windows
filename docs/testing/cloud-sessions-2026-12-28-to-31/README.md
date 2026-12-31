# The three cloud sessions: every test, by date and time

Written 2026-12-31, 09:27 UTC (14:57 India time), from GitHub's own logs, the commits and the notes of the sessions.

| Session | Worked (UTC) | Document |
|---|---|---|
| 306, speech to text without a key | 2026-12-28 20:49 to 2026-12-29 19:05 | [306](2026-12-29-session-306-speech-to-text.md) |
| 307, clicking and four cursors | 2026-12-28 20:49 to 2026-12-29 11:41 | [307](2026-12-29-session-307-clicking-four-cursors.md) |
| 308, larger tasks on the screen | 2026-12-28 20:48 to 2026-12-29 12:49 | [308](2026-12-29-session-308-larger-tasks.md) |
| Repairs and all three together | 2026-12-31 08:18 to 09:26 | below and [change 316](../../changes/316-every-failing-test-repaired.md) |

## Is everything passed?

**Every program test that can run without a person passes now. That does not mean NEXUS is finished:**

- **Nothing was run on the owner's laptop**, with a microphone or with a real AI model. Automatic tests alone allow 3 stars at most.
- **Three goals are not reached:** 97 of 100 spoken commands (about 78), four cursors in half the time of one (0.77 to 0.93), and no wrong end in the larger tasks that were
  kept aside (about 1 in 8,000).
- **The real clicks and the 200 tasks in real windows were not repeated** after the repairs of 2026-12-30 (`48eb1530`), which changed how clicks are understood and when a larger task asks.
- About 100 tests are skipped on every machine, because they need a microphone, a key, an account or a desktop nobody uses.

## Program tests: passed and failed

| | Windows: passed | failed | Linux: passed | failed |
|---|---:|---:|---:|---:|
| Where all three began, first run | 4,625 | 1 | 4,575 | 1 |
| 306 at its end, 2026-12-29 19:05 | 4,636 | 1 | 4,586 | 1 |
| 307 at its end, 2026-12-29 11:41 | 4,648 | 1 | 4,598 | 1 |
| 308 at its end, 2026-12-29 12:49 | 4,677 | 1 | 4,627 | 1 |
| 307 and 308 joined, 2026-12-30 16:28 | 4,739 | 2 | 4,662 | 1 |
| 307 and 308 for `main`, pull request 136, 2026-12-31 08:06 | **4,748** | **0** | **4,697** | **0** |
| 306 with today's repairs, `28016eae`, 2026-12-31 08:52 | **4,661** | **0** | **4,611** | **0** |
| **306, 307 and 308 together**, tried here, 2026-12-31 09:10 | not run | | **4,709** | **0** |

The rows overlap (most tests are the same), so they cannot be added up. The last two rows and pull request 136 count more test programs than the rows before; the next section says why.

On the three together also: 14 of 14 screen checks, 7 of 7 Python checks, 145 of 145 worker tests.

## Tests with real windows and large amounts of data

| Test | Cases | First result | Last result | Passed? |
|---|---:|---:|---:|---|
| Real clicks on GitHub's Windows machine (307) | 14 runs, 14,083 clicks | 878 of 1,009 | 1,003 of 1,007 | nearly: 4 wrong |
| Four cursors in real windows (307) | up to 360 plans a run | 230 of 300 | 360 of 360, then 100 of 100 | yes; speed goal no |
| Larger tasks in real windows (308) | 7 runs of the same 200 | 147 of 200 | 200 of 200, four times | yes, with a scripted model |
| Simulated requests to click (307) | 4,000,000 | 80.9 of 100 | 98.98 of 100 | measured |
| Simulated larger tasks (308) | 1,000,000 in the last round | 1,263 broken rules in 50,000 | 0 in 900,000 open ones, 10 in 100,000 kept aside | open part yes, kept aside no |
| Text commands with real Indian mistakes (306) | 2,000,000 | 75.1 % | 77.7 % | goal 97 % not reached |
| Real people giving commands (306) | 407 | 48.9 % | 50.9 %, with Parakeet Ultra 61.2 % | goal not reached |
| Ordinary sentences that must do nothing (306) | 200,000 | 141 of 20,000 did something | 0 of 200,000 | yes |

## Every failing test, and what became of it

| Test | What was wrong | Whose fault | Repaired in | Tested again |
|---|---|---|---|---|
| **A** `a_closed_port_is_noticed_at_once` (Windows) | It expected nothing on port 80. GitHub's Windows machine has a web server there | the test | `48eb1530` (307 and 308), `28016eae` (306) | passes on Windows |
| **B** `every_wording_reaches_its_feature` (Linux) | "Check for windows updates" exists on Windows only. The repair of 2026-12-26 was lost when branches were joined | the test | `7c7516aa` (307 and 308), `28016eae` (306) | passes on Linux and Windows |
| **C** `probe_phrases_reach_the_right_page_through_the_parser` (Windows), in 306 | "Open mic settings" opened NEXUS's own settings | **NEXUS** | `a9e7f176` | passes since then |
| **C** the same test, in 307 | "Open sign in options" pressed a button of that name | **NEXUS** | `f8ae7c68` | passes since then |
| **D** `what_the_cloud_model_would_see_with_and_without_the_profile` (Linux, 2 runs of 45) | A time limit of 100 ms on a busy machine: 122 and 165 ms | the test | `28016eae`: the fastest of three tries counts, the limit stays | passes on Linux |
| `test_latest_pr_variations`, `test_plain_pr_in_repo_lists_prs` (Windows) | They only pass when "zync" is among the user's own projects | the test | `c1b8e3a5`, taken over in `28016eae` | pass on Windows |
| 11 tests about clicks and tabs in 307, `dde8db81` | The new clicking took "open a new tab" | **NEXUS** | `e87a2004`, `0d48a87e` | pass since then |
| No test at all: 1 run of 307, 6 of 308 | The code did not compile | the change | `e7dda05a`, `e9a750ff` | runs since then |
| No Windows test: 2 more runs of 307 | Unused functions stopped the job | the change | `e7dda05a` | runs since then |

## What this check found that nobody had noticed

1. **One red test hid others.** GitHub stops after the first test program that fails. Because A failed in every run, the programs after it, 23 to 27 tests today, **never ran on
   Windows** for 306, 307 or 308. When A was repaired, two of them failed at once.
2. **A real fault went unseen for ten runs** of 306 (C), because the job was red anyway.
3. **Two runs of real clicks are missing in the note of 307:** 985 of 1,010 and 963 of 1,000. They lie between the others and change no conclusion.

The rule from it: a red job is repaired first, also when its fault looks harmless.

## Next

1. 306 is not in `main` and not in pull request 136. It joins without a clash in the code, only one line of `THIRD_PARTY_NOTICES.md`. The owner decides.
2. After joining, one run on Windows with all three: compiled and tested together only on Linux so far.
3. The real clicks and the 200 real tasks once more on GitHub's Windows machine, with the joined code.
4. The live run on the laptop: 100 spoken commands with Parakeet Ultra, 100 spoken clicks, 50 larger tasks with a real AI model.
