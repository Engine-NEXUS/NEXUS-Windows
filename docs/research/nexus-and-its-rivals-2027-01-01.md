# Larger tasks: NEXUS beside its rivals (1 January 2027)

Follows the full table of [31 December](nexus-and-its-rivals-2026-12-31.md). This one is only about larger tasks: one sentence with several steps or programs.
What was built: [note 321](../changes/321-larger-tasks-by-itself.md).

**Stars stay as they are: NEXUS 3, Benson 4, Skydive 4.5 for larger tasks.** NEXUS got much better here, but the microphone, the app and real mail or chat programs were not
part of any test. By our own rule that is 3 at most.

## The same 176 larger tasks

Sentences from NEXUS's own simulator, for example "open WordPad and write … , then send Ann … in Slack". No AI model was connected to any of them.

| | NEXUS | Benson 2.0 | opensky 0.9.22 |
|---|---:|---:|---:|
| finished without an AI model | **115** | 0 | 0 |
| passed on to a model, or stopped and said why | 61 | 176 | 172 |
| wrong thing | 0 | 0 | 4 |

**How to read it**

- **The test favours NEXUS.** The sentences come from NEXUS's simulator, and NEXUS worked on that simulated desktop. The others only got the sentence, to see what they do with it.
- "Passed on" is not a failure. Benson and opensky are built to let a model do larger tasks, and a strong model may do them well. That needs a paid key or login and was **not** measured.
- opensky's 4 wrong ones: it typed the rest of the whole sentence as text.
- Since 31 December none of the rivals changed its code for larger tasks.

## On real Windows

NEXUS alone, on GitHub's machine: 226 of 226 tasks without any AI model and 200 of 200 with a scripted stand-in model, no false "done". Real Notepad, Explorer, Settings
and Edge, but our own test pages and written sentences. The rivals were not run there: they need a login or a paid key.

## How the others do it, and what NEXUS has of it

| Idea | From | In NEXUS |
|---|---|---|
| Several steps in one answer of the model, stop at the first that fails | Benson, freefall (8 steps), DeskDive (3) | yes |
| Send only what changed on the screen | freefall | no: each request sends a short list of the window, about 820 tokens in the simulator |
| "Finished" is checked against the screen, because models say it too early | Benson | yes, and stricter: every part of the sentence is checked by itself |
| No typing when the keyboard is somewhere else | Benson | yes, checked right before |
| Look once more with fresh eyes after "done" | Benson | no: it costs another request, and the check above does this without a model |
| Record a task and play it again | Benson | partly (undo, repeat, remembered steps) |
| Do the plain steps of a larger task without any model | not found in the five we read | **new in NEXUS** |

Only ideas were taken. No code was copied.

## What is needed for 4 and for 4.5

- **4:** the app on a real laptop: 50 larger tasks, spoken, in the owner's own programs, and at least 45 right with no false "done".
- **4.5:** the same with 100 tasks over several days, with a real AI model for the free ones (poems, summaries), and no wrong message, deletion or purchase.
