# NEXUS and its rivals, out of 5 (31 December 2026)

Follows the table of [30 December](nexus-and-its-rivals-2026-12-30.md). Retest behind it: [note 318](../changes/318-three-sessions-retested-together.md).

**NEXUS, joined code: 3.27 of 5. On 16 December it was 2.54.** The stars are the same as yesterday. What is new is proof: all three cloud sessions passed together on
Windows, and two rivals were run.

## Two rivals were run

| Program | Version | Its own tests, run here on Linux |
|---|---|---|
| NEXUS | joined code of 31 December | 4,710 passed, 0 failed (Windows: 4,761 and 0) |
| Benson | 2.0, commit `bac828e` | 5,584 passed, 0 failed, 2 skipped |
| opensky | 0.9.22, commit `5a99f75` | 2,119 passed, 0 failed, 14 skipped |

Numbers of tests say nothing about which program is better. They show that each one works as its makers meant it to.

## The same sentences for all three

Each sentence went as text through the program's own code. "By itself" = the right thing, at once, without an AI model and without cost. "Passed on" = left to an AI
model, which may well do it right; no model was connected, so that part was **not** measured.

| Sentences | | NEXUS | Benson | opensky |
|---|---|---:|---:|---:|
| 100 new everyday commands | right, by itself | **64** | 19 | 11 |
| | passed on | 21 | 80 | 88 |
| | **wrong thing** | **15** | 1 | 1 |
| 32 commands from opensky's own voice test | right, by itself | 27 | 13 | **32** |
| | wrong thing | 3 | 0 | 0 |
| 30 ordinary sentences | started something | 0 | 0 | 0 |

**Corrected later the same day.** The test read only the command parser. "Open Spotify and then open Discord" had been counted as wrong, but the program splits it into two
steps. "Press control s" and "press command shift p" had been counted as right, but outside Ghost mode the program answered that it cannot do that. The first two cancel
out (64 stays 64); the third makes 28 into 27.

**After the repair ([319](../changes/319-wrong-commands-repaired.md)):** of the same 100, NEXUS does 80 by itself, passes on 17, answers 3 with a question or "I can't do that
yet", and does the wrong thing in none. Of opensky's 32: 30, 2 passed on, none wrong. **This is no blind result any more:** NEXUS was repaired with these sentences in view,
the rivals were not. The table above stays the fair comparison.

**How to read it**

- NEXUS does far more by itself, in particular clicking by name, sound and timers. The two others do so little by themselves on purpose: the AI model is their main way.
- **NEXUS is wrong more often: 15 against 1.** The others leave a sentence they do not know to the model, and NEXUS sometimes guesses. This was the clearest thing to repair.
- The 100 sentences were written for this test and fixed before any program saw them. They were written, and judged, by the same AI session that works on NEXUS. The 32 are opensky's own, so they favour opensky.
- Benson hears "stop" in its voice part, before the part tested here; it is counted as right. "Show the desktop" is counted as right too: understood, but there is no desktop on the test machine.
- All sentences and verdicts: [data](data/rivals-2026-12-31-sentences.tsv).

## Stars

Same rules as before: NEXUS gets 3 at most for a part that only has automatic tests. Rivals' stars are estimates from code and documents, 4 at most (Skydive 4.5).

| Place | | Average | Since 30 December |
|---:|---|---:|---|
| 1 | Benson 2.0 | 3.58 | same |
| 2 | **NEXUS, joined code with 306** | **3.27** | same |
| 3 | Skydive (3.7 over the rows it offers) | 3.12 | same; closed and paid, not run |
| 4 | opensky 0.9.22 | 2.96 | same; small repairs |
| 5 to 12 | Pillow 2.77, JARVIS 2.73, iCode Dive 2.69, DeskDive 2.62, bungeejump 2.46, OpenUltron 2.42, Jarvis (isair) 2.15, Dexter 1.12 | | not rated again |

The copy on the laptop, as built on 28 December, stays at 3.15.

**How much better NEXUS became since 16 December**

| Area | 16 Dec | Now | |
|---|---:|---:|---:|
| Pointing and drawing on the screen | 1.5 | 4 | +2.5 |
| Undo, repeat, remember steps | 1 | 3 | +2 |
| Larger tasks in several steps | 1.5 | 3 | +1.5 |
| Safety and asking first | 2.5 | 4 | +1.5 |
| Wake by name | 2 | 3 | +1 |
| Windows, apps and clicking | 2.5 | 3.5 | +1 |
| Speech to text | 2.5 | 3 | +0.5 |
| Spoken answers | 4 | 4 | 0 |
| Mail, calendar, memory | 3 | 3 | 0 |
| Coding agents and GitHub | 3.5 | 3.5 | 0 |
| Look and settings | 3.5 | 3.5 | 0 |
| Setup for a new user | 2 | 2 | 0 |
| Size and memory use | 3.5 | 3 | -0.5 (the old star had no proof) |
| **Average** | **2.54** | **3.27** | **+0.73** |

**Why 306, 307 and 308 did not add stars today:** clicking has 1,005 of 1,006 and larger tasks 200 of 200, but on GitHub's machine, with written sentences and a scripted model.
Speech has only been measured on recordings. One evening on the laptop decides it: 100 spoken clicks, 50 larger tasks with a real model, 100 spoken commands.

## Skydive

Not run: it needs a paid ChatGPT plan and a Windows or Mac desktop. Reports say it reached Windows on 18 December, with one free hour a week for Plus until 2 January
([incredible.one](https://www.incredible.one/blog/skydive-for-windows-and-eu), [tldrdailynews.com](https://tldrdailynews.com/news/technology/technology/openai-skydive-expands-to-windows-and-budget-plans-amid-criticism-of-cost-and-safety-qlb2lo959l)). No independent measurement was found.
