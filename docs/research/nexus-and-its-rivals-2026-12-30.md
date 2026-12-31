# NEXUS and its rivals, out of 5 (30 December 2026)

Replaces the table of [28 December](nexus-and-its-rivals-2026-12-28.md). Tests behind it: [test results](../testing/test-results-2026-12-30.md). State of the work:
[handover](../history/handover-2026-12-30.md).

**Second rating, 30 December, evening:** after the repairs of [note 310](../changes/310-clicking-and-larger-tasks-joined.md) the joined code goes from 3.31 to **3.35**. Only larger tasks moved, from 2.5 to 3:
it asks before "End task" and "Force quit" again, and starts for 33 of the 50 everyday tasks instead of 18. The daily copy stays at 3.23.

**Third rating, 30 December, night: lower, because the proof was checked** ([note 315](../changes/315-stars-only-with-proof.md)). Speech to text and size go from 3.5 to **3** in both NEXUS columns. The daily copy goes from 3.23 to
**3.15**, the joined code from 3.35 to **3.27**. Nothing got worse; those stars had no proof. The three rows with 4 keep it: safety (26 of 26 real button questions), pointing (30 of 32), spoken answers (real use).
All tables below are up to date.

**How to read the stars**

- **No rival was run here.** Their stars are estimates from code and documents, 4 at most (Skydive 4.5).
- NEXUS gets 3 at most for a new part that only has automatic tests, and 4 only after a run on the owner's laptop.
- "none" counts as 0.
- **Daily copy** = what runs on the laptop today (built 28 December, 18:18). **Joined code** = that plus everything finished since, including clicking (307) and larger tasks (308). The joined code is
  on the local branch `integrate/307-308`; it is not installed and not on GitHub. Speech (306) is unfinished and not counted.

## The table

| Area | NEXUS 16 Dec | NEXUS daily copy | NEXUS joined code | Skydive | Benson 2.0 | opensky 0.9.21 | OpenUltron |
|---|---:|---:|---:|---:|---:|---:|---:|
| Wake by name, hands-free | 2 | 3 | **3** | none | 3.5 | 2.5 (new) | 3 |
| Speech to text on this kind of laptop | 2.5 | 3 | **3** | 4.5 | 4 | 3.5 | 2.5 |
| Windows, apps and clicking | 2.5 | 3.5 | **3.5** | 4.5 | 4 | 4 | 3 |
| Larger tasks in several steps | 1.5 | 1.5 | **3** | 4.5 | 4 | 4 | 3 |
| Undo, repeat, remember steps | 1 | 3 | **3** | 1.5 | 3.5 (was 3) | 3 | 1 |
| Safety and asking first | 2.5 | 4 | **4** | 4 | 4 | 4 | 3 |
| Pointing and drawing on the screen | 1.5 | 4 | **4** | 4.5 | 4 | 3.5 | 1 |
| Spoken answers | 4 | 4 | **4** | none | 3.5 | 2 | 3.5 |
| Mail, calendar, reminders, memory | 3 | 3 | **3** | 3 | 2.5 (was 2) | 0.5 | 3.5 |
| Coding agents and GitHub | 3.5 | 3.5 | **3.5** | 2.5 | 1.5 | 1 | 1 |
| Look and settings | 3.5 | 3.5 | **3.5** | 4 | 4 | 4 | 3.5 |
| Setup for a new user | 2 | 2 | **2** | 4 | 4 | 4 | 2 |
| Size and memory use | 3.5 | 3 | **3** | 3.5 | 4 | 2.5 | 1.5 |
| **Average** | **2.54** | **3.15** | **3.27** | **3.12** | **3.58** | **2.96** | **2.42** |

All, best first:

| Place | | Average | Change since 28 December |
|---:|---|---:|---|
| 1 | Benson 2.0 | 3.58 | up from 3.50 |
| 2 | **NEXUS, joined code** | **3.27** | 3.23 then; by today's stricter reading that was 3.15 |
| 3 | Skydive | 3.12 (3.7 over the rows it offers) | none |
| 4 | opensky 0.9.21 | 2.96 | up from 2.77 |
| 5 | Pillow | 2.77 | not looked at again |
| 6 | JARVIS (ankitjha67) | 2.73 | no new code since 22 December |
| 7 | iCode Dive | 2.69 | not looked at again |
| 8 | DeskDive | 2.62 | three small changes |
| 9 | bungeejump | 2.46 | no new code |
| 10 | OpenUltron | 2.42 | repairs only |
| 11 | Jarvis (isair) | 2.15 | no new code since 21 December |
| 12 | Dexter (sai2151672) | 1.12 | not looked at again |

The single rows of the places 5 to 9, 11 and 12 are in the table of 28 December.

## How much was caught up, how much is left

| Measured by | 16 December | Now (joined code) | Caught up | Left |
|---|---:|---:|---:|---:|
| Stars missing until every area has 4 | 19 | 9.5 | **9.5 of 19 (50 %)** | 9.5 |
| Gap to the best open rival, Benson | 1.04 | 0.31 | **70 %** | 0.31 |
| Areas at 4 or more | 1 of 13 | 3 of 13 | 2 | 10 |

The gap of 16 December is measured against today's Benson. Since 28 December the gap has hardly become smaller: NEXUS gained 0.12 (larger tasks) and Benson 0.08. The review of the proof then took 0.08 away again.

**Against each one (joined code, 13 areas)**

| | NEXUS ahead | Level | NEXUS behind | Behind in |
|---|---:|---:|---:|---|
| Skydive | 4 | 2 | 7 | speech, clicking, larger tasks, pointing, look, setup, size |
| Benson 2.0 | 3 | 2 | 8 | wake, speech, clicking, larger tasks, undo, look, setup, size |
| opensky 0.9.21 | 6 | 2 | 5 | speech, clicking, larger tasks, look, setup |
| OpenUltron | 8 | 4 | 1 | mail and calendar |

NEXUS has a better average than Skydive because Skydive has no wake word and does not speak. **At working on the screen, Skydive is still clearly better.**

**Where the 9.5 missing stars are**

| Area | Now | Missing to 4 | What brings it |
|---|---:|---:|---|
| Setup for a new user | 2 | 2 | one installer that works without a key; not started |
| Larger tasks | 3 | 1 | a real AI model and a run on the laptop; 17 of 50 everyday tasks still do not start |
| Wake by name | 3 | 1 | recordings of the owner's voice, plan 270 |
| Undo, repeat, remember | 3 | 1 | named skills, as Benson has them now |
| Mail, calendar, memory | 3 | 1 | not planned yet |
| Speech to text | 3 | 1 | a new Groq key, finish 306, 100 commands by the owner |
| Size and memory | 3 | 1 | measure the whole app with the speech engine running |
| Clicking | 3.5 | 0.5 | 100 spoken clicks on the laptop |
| Agents and GitHub, look | 3.5 each | 0.5 each | not planned yet |

If the live runs of 306, 307 and 308 go well, speech and clicking can reach 4 and larger tasks 3.5. That makes **3.42** on average (an estimate).

## Why these stars

- **Clicking stays at 3.5.** On GitHub's Windows machine 1,003 of 1,007 real clicks were right, which is very good. But NEXUS itself, with a voice, has never done it on the laptop.
- **Larger tasks: 1.5 to 3.** 200 of 200 tasks in real Windows programs, but the "AI" there was a script that knew the way. Of 50 everyday tasks written for this check, 33 start the new part now (18 before the repairs). 3 is the most that tests alone can give.
- **Coding agents stay at 3.5:** the icon of a closed agent can stay for up to 15 minutes, and work in the cloud is not shown ([plan 311](../features/311-benson-setup-routine-and-agents-plan.md), step 1).
- **Benson 2.0** came out on 30 December. On Windows it now has skills ("save that as a skill called morning setup"), a second browser that works in the background, and a memory that can learn by itself. The skills
  are in its Windows code; nothing of it was run.
- **opensky 0.9.21** came out on 30 December with "Hey Opensky", off at first. Its makers report 162 of 168 computer voices heard on Windows, 30 of 42 with strong accents, and no real person tested.
- **Skydive** runs on Windows since 18 December. Until 2 January, Plus subscribers can use it for one hour a week without paying more
  ([usefulai.com](https://usefulai.com/news/openai-skydive-windows), [fourweekmba.com](https://fourweekmba.com/ai-openais-skydive-hit-windows-in-4-days-free-hour-ends-jan-2/)).

## What to copy next (all MIT)

| From | What | For |
|---|---|---|
| [Benson](https://github.com/kenveroworks/benson) 2.0.0, `windows/src/Benson.Core/Brain/Skill*.cs` | do a task once, give it a name, say the name | undo and remember, 3 to 4 |
| Benson 2.0.0 | asks the model again when it does not answer; one badly written step does not end the task | larger tasks |
| [opensky](https://github.com/saadkamal/opensky) 0.9.21 | the yes to paying or deleting is a number that is new each time ("Allow 47"), so a video cannot say it | safety |
| [freefall](https://github.com/walidboulanouar/freefall) 0.5.0 | sends the model only what changed on the screen; its makers report 43 % lower cost for each task | larger tasks |
