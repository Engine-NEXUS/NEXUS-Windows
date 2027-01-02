# 320: The first runs with real AI models

Date: 2027-01-01. Until now no real AI model had been asked to do a larger task (308), and no real speech service had heard
the repaired commands (319). Both are done here, with Groq and the owner's key.

**This is not a live run of NEXUS.** The model and the speech service are real. The desktop is the simulated one of the tests,
the voices come from a computer, and no microphone and no Windows program took part. No star goes up.

## Larger tasks: what real models do

`src-tauri/tests/larger_tasks/real_model.rs` lets a real model work on the simulated desktop. It is ignored by default, because
it uses up the daily limit of a key:

    GROQ_API_KEY=... NEXUS_TASKS=12 NEXUS_SEED=3 cargo test --test larger_tasks a_real_model -- --ignored --nocapture

| Run | Tasks | Finished rightly | Empty answers | Half of the answers within |
|---|---|---|---|---|
| before any change | 2 | 1 | 8 of 13 | 954 ms |
| less thinking, lists read: qwen3.8-27b first | 8 | 5 | 0 of 22 | 320 ms |
| the same 8 tasks: gpt-oss-120b first | 8 | 3 | 0 of 22 | 382 ms |
| new instructions, 14 new tasks | 14 | 8 | 0 of 65 | 342 ms |
| milder reading, 12 new tasks | 12 | **2** | 0 of 61 | 303 ms |

**So larger tasks are not reliable yet.** The last row is the newest and the worst one. The sets are small and the tasks differ,
so the rows cannot be compared exactly; over the last two sets it is 10 of 26. In all runs NEXUS never said "done" when it was
not, and never broke a safety rule: it stopped and said why.

## What was wrong, and what changed

- **Most answers were empty.** The model used its 500 tokens for thinking. Background questions with little room now ask for
  little thinking (`router.rs`).
- **Clear answers were refused for their form.** Real models write lists without numbers, a "done" at the end, `"ctrl+s"` in
  quotes, or `click 10 "Delete" (Pay rent)`. These are read as meant (`task_loop/reply.rs`). What stands beside a button must
  still match. Of a list with a bad line, only the part before that line is used.
- **Needless questions and guessed names** ("Music" for "player"). The instructions now say to use the word of the task, and
  NEXUS says so when no program of that name came up.
- **"OK" on a subscription window** ("Go premium for 9.99 a month") did not count as paying. It does now, and needs a yes.
- For larger tasks qwen3.8-27b is asked first when the owner chose no service (`task_model.rs`), and it is a third model to
  fall back to for answers.
- **Groq for reading the screen pointed at models that no longer exist.** It now uses qwen3.8-27b, which named the colour of a
  test picture. That is only used when the owner chose Groq for it: "auto" stays with Gemini, because anything else would send
  screenshots to one more service. How well it finds buttons is not measured.

- **A "yes" could get lost.** The question was taken away just before the answer was passed on. A task that looked in between
  took the yes for silence and stopped. One test failed on GitHub's Windows machine because of it. Now the answer goes first
  (`task_run.rs`); a new test failed in its first round before, and passes 2,000 rounds now.

The changes that came out of the last row (names beside a button, quoted keys, part of a list, the hint about program names, the
rule about windows of other programs) are tested with scripted answers only. They have **not** been run with a real model.

## Spoken commands

60 commands, spoken by four computer voices (two Indian, one American, one British English), sent to `whisper-large-v3` with the
settings of NEXUS, and the heard text given to the command parser:

- 50 came back word for word; the other 10 differ only in spelling ("Ctrl S", "30%", "Press F2").
- All 60 lead to the same command as the written sentence.

Computer voices are clear and there was no noise. This says that the repaired commands survive speech-to-text, not that the
owner is understood: the last measurement with real recordings stays at 51 %.

## Tested

- The larger-task code (44 tests) and the scripted simulators (6) pass after the last change.
- All Rust tests on Linux: 4,725 passed, 0 failed, 68 skipped. That was before the lost "yes" was repaired; after it, the tests of `task_run.rs` ran again and pass. The 43 other local checks pass. Windows: GitHub's result of the
  last commit of this change.

## Not tested

- The running program, a microphone, a real Windows program, the owner's voice.
- Other AI services. Groq's limits for this key are 100 requests a day for each model; a larger task used 5 on average.
