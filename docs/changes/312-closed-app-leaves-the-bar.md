# 312: The icon of a coding agent goes when its app is closed

2026-12-30, branch `integrate/307-308`. Step 1 of plan [311](../features/311-benson-setup-routine-and-agents-plan.md), first row. **Not in the daily copy.**

## What was wrong

Change [283](283-a-closed-agent-is-no-longer-tracked.md) lets go of an agent when its program ends. But a desktop app can go on without its window: next to the clock, or in the
background. Then the program lives, and its icon stayed in the bar for up to 15 minutes, or as long as messages came.

## What changed

- **An app that had a window and has none any more for 3 seconds counts as closed.** Its icon leaves the bar. Minimised, on another desktop, or a second window still open: it stays (`agent_gone.rs`).
- Opened again while the work goes on: the icon comes back.
- A message from the closed app does not bring the icon back. A session that starts while the app is closed does not show either.
- **Closed is not finished.** The work goes on, keeps the laptop awake and still reports its end. "Is Claude still working?" gets the true answer. The order to save work at low battery still reaches it.
- A question that waits for a yes is still shown; nobody could answer it otherwise.
- 15 minutes without a message behind a closed window: NEXUS lets go of it and no longer keeps the laptop awake for it (before: 6 hours). A later message picks it up again.
- An agent in a terminal has no window of its own and keeps the old rule.
- The screen is no longer kept on for an agent that is not in the bar.

## Tested

| Test | Result |
|---|---|
| Real program with two real windows (`webhook.rs`, `an_app_that_goes_on_without_its_window_leaves_the_bar`): minimised, one of two closed, both closed, new message, opened again, ended | passed. Gone after 3.5 s, back after 0.5 s |
| Real programs that end (`closing_the_real_program_ends_its_tracking`) | passed. Gone after 2.3 s |
| Whole library | 4,695 passed, 0 failed |
| The same as GitHub builds it, in one run | passed, 0 failed |
| Compile checks, dead code, events, agent-watch harness, contract and deliberate faults, clicking harness, rules for the repository | passed |

Four local checks were red only because a package is missing on this laptop (`pytest`, `numpy`, the packages of the Worker). None of them reads the changed files.

The test program is a copy of PowerShell called `codex.exe`. It hides its window the way a desktop app does.

## Not tested

- Closing the real Antigravity or Claude app. They are the owner's and were open with work in them.
- The bar on the screen, in the test copy or in the daily copy.

## Known limits

- Two projects in two windows of one app: closing one of them changes nothing, because both belong to one program.
- An app that was already without a window when NEXUS started is not known to have had one. Its icon shows until the app was seen open once.
- Agents that work in the cloud are still not shown. That is the second row of step 1 in plan 311.
