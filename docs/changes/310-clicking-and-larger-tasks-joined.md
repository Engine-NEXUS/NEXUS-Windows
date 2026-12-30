# 310: Clicking and larger tasks joined, and the faults of the retest repaired

2026-12-30. Branch `integrate/307-308`: [307](307-clicking-and-four-cursors.md) and [308](308-larger-tasks-on-the-screen.md)
on top of 304. The faults come from [the retest](../testing/test-results-2026-12-30.md).

## What was wrong, and what changed

| Was | Is |
|---|---|
| 307 and 308 did not compile together | One line in `task_run.rs`: a larger task knows the cost "ends a program" |
| **A larger task pressed "End task" and "Force quit" without asking.** That line alone did not help: `needs_yes::named` does not know these names, only `press` did | `needs_yes::costs` answers for both. A test holds 20 names against the normal click |
| Two of three everyday tasks never started. A task whose result cannot be proven was refused, and the program opener then looked for an app called "paint, choose the red colour and draw a circle" | `task_loop/steps.rs`: two or more steps, at least one of them nobody's command, about something on a screen. The run ends with "please check" instead of "done" when the screen proves nothing |
| "Open the third link on this page", "just hit okay once", "scroll down till terms and conditions" were not understood | `click_target.rs` |
| "Press reporters were waiting outside" pressed keys, "tick marks on the wall were made by the painter" ticked a box | `tells_a_story` |
| One test failed on every GitHub Windows run: it expected nothing on port 80, and GitHub's machine has a web server there | It compares with port 80 now |
| The licence table called the owner of Benson "Keneru" | Kenvero |

## Tested

Own sentences. The fresh ones were written before their first run, by one AI model; the rule was then tightened with the first
set and the "window" fault of the second.

| Sentences | Before | Now |
|---|---:|---:|
| 50 tasks of the retest: start one | 18 | 33 |
| 20 fresh tasks | | 19 |
| 12 fresh tasks, second set | | 10 |
| 22 fresh sentences of everyday talk: start nothing | | 20 |

- Whole Rust library in one run: 4,692 passed, 0 failed, 101 left out (they need a live machine or are measurements).
- The build GitHub tests (`custom-protocol,admin-brain`): library 4,705 passed, 0 failed, run in two halves; the other test
  programs 27 passed, 0 failed.
- Screen: 1,491 passed. Ten project rules, the type check and the check for unused code: passed.
- 15,000 simulated tasks: no rule broken, no false "done".

## Not done

- **Not run live**, not in the owner's copy, and no real AI model was asked. Larger tasks go from 2.5 to 3 stars, the most that tests alone
  can give; every other rating is unchanged.
- "Put the plates on the table and call your brother" and "search your pockets and check the car once more" still start a
  larger task. That comes from the rules of 308. Larger tasks are off by default.
- The false "done" of the retest (seed `301220095818`) stays: the simulated page itself overwrites a box that has scrolled out
  of sight, just before the form is sent.
