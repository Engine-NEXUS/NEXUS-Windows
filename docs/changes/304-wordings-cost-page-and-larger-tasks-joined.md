# 304: Everyday wordings, the cost page and larger tasks in one branch

Status 2026-12-29: joined and tested on the laptop, branch `integrate/300-301-302`. Not run live, not in the daily copy.

## What was wrong

- Changes [300](300-wordings-in-bulk.md), [301](301-ai-use-and-cost.md) and [302](302-larger-tasks-core.md) each stood on their own branch, away from 286 to 299 and 303.
- The handover said 300 joins without a clash. That was only true from the right starting point: a plain `git merge` clashed in 15 files, because this branch held pull request 135 as copied
  commits. The tree of `main` with 133, 134 and 135 is exactly the same as commit `afb4c00f` here, so that is now recorded as an empty merge.
- The prepared patch of 29 December held an older 300. Its branch has since got its own, wider repair for the pages of the Windows settings.

## What changed besides the merges

- **"Open app settings", "browser settings", "time settings"** no longer open the settings of NEXUS. The repair on the branch of 300 had missed them; a test sentence of the first trial merge found it.
- **The cost page also counts the AI service the user chose** (303). A service that is only too slow counts as "stopped", with an estimated cost, because it may have done the work. The prepared code called
  that "refused", which costs nothing.
- Two rules that could never run are gone (two compiler warnings).

## Tested

On the owner's laptop (Windows), on the final code:

| Check | Result |
|---|---|
| All Rust library tests in one go | 4,626 passed, 0 failed, 99 ignored |
| Rust integration tests, with the larger-task simulator | 23 passed, 0 failed |
| Screen: types, build, tests, gates | all 14 checks passed |
| Contributor setup | 3 of 3 passed |
| Compile checks, desktop and agent test programs | all 9 passed |
| Voice, Python and Worker checks | 7 could not run here: `numpy`, `pytest` and the Worker's packages are missing on this laptop. GitHub runs them |

The first full run failed one test ("open app settings", above). It passes since the repair.

## Not tested

- Nothing live: no voice, no real AI service, no real bill. Larger tasks (302) are still not connected.
- "Open app settings" goes on to the older parsers now. What they make of it was not changed.
