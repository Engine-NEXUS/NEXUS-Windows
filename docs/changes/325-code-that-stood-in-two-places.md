# 325: Code that stood in two places

Date: 2027-01-02. Code quality, step 1 of 3 ([plan 323](../features/323-production-ready-plan.md)).

## What was wrong

- 4,086 lines of the app stood in two or more places (runs of eight or more equal lines, tests not counted). A repair in one copy did
  not reach the other, and some copies had already drifted apart.
- Normal mode and Ghost mode each had their own list of commands. Two commands were missing outside Ghost mode: "analyse this website"
  and "recreate it" did nothing there.
- After NEXUS asked "which project?", a list of pull requests was only spoken. The panel stayed closed.
- The check whether a program runs as administrator was written out three times. Two of them never gave the Windows handle back, so
  each check leaked one.

## What changed

- `own_command_turn` in `orchestrator.rs` is the one list of commands for both modes. Short helpers say the reply and end the turn.
- `src-tauri/src/util.rs` holds the small helpers that were written out again and again: clock, capital letter, words, web address
  encoding, Markdown, distance between two words.
- One way each for: speech to text of a command, playing a spoken line, asking the deploy services, GitHub watching, the list of open
  windows, Google Maps questions, Gemini and OpenAI-style answers, notification events.
- In the frontend: `tauri.ts` (is this the app, call Rust, open a link), `useTauriEvent.ts`, `useOrbRect.ts`, and one repository card
  for the three GitHub lists.
- New check `scripts/check-copied-code.mjs`, in CI and in `ci-local.mjs`. The baseline may only shrink, so new copies fail.

1,267 copied lines in 46 files are left. 114 are in the microphone code, which stays as it is until somebody can test it with a
microphone. Some others are only for macOS and cannot be compiled here.

## Tested

- All Rust tests on Linux: 4,743 passed, 0 failed, 68 ignored as before.
- Type-check of the real Windows build, without warnings.
- Frontend 1,491 and the three harnesses that compile single app files on their own (139 and 168 passed, the third type-checked).
- The texts that NEXUS writes into other agents' settings are byte for byte the same as before.

## Not tested

- Nothing was run on a real Windows desktop, and nothing was spoken to it. The Windows code was type-checked only.
- Spoken answers, the volume while speaking, and the cloud services were compared by reading and by the existing tests.
