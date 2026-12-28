# 271: Every area to 4 stars (2026-12-27)

Goal of the owner: 4 stars in every area, then close to 5, with code taken from open projects where they are better. Comparison and the
table of stars: [268c](268c-nexus-and-the-other-open-projects.md).

**Rule:** a star goes up only after a live run. 4 stars means: the test in the last column passes on the owner's laptop.

| Area | Now | What is missing | Taken from | 4 stars when |
|---|---:|---|---|---|
| Undo, repeat, remember steps | 3 | Built (change 294), works live for opening apps; clicks and shortcuts in a replay are untried | bungeejump `memory.rs` | The second time a task with clicks runs without an AI call on the real screen |
| Windows, apps and clicking | 3.5 | Right on NEXUS's own test window (26 of 26) and for window commands; open: buttons in other programs, browser reopening | done, needs a live run | 19 of 20 spoken window and click commands right, in ordinary programs |
| Speech to text | 3.5 | Words are known 0.41 to 0.62 s after speech in the run of 2026-12-28 (0.6 to 1.3 s the day before); the owner's sentences are not counted yet | the pause of 0.4 s is now the largest part | Under 0.5 s; 19 of 20 of the owner's sentences right |
| Wake by name | 3 | A new model, trained on the server | plan [270](270-wake-word-that-answers-plan.md) | 19 of 20 calls, at most one false call a day |
| Safety and asking first | 4 | Built (change 295): 40 of 40 risky requests are held, before 22; the question and the press work on the real screen (26 of 26). Open: other programs' windows | opensky word lists, DeskDive command words | reached |
| Pointing and drawing | 4 | Built (change 299): 30 of 32 questions marked the right thing in five programs. Open: the picture model, a second monitor | opensky pointing and label code | reached |
| Larger tasks | 1.5 | A loop that looks, acts and checks again | opensky, DeskDive | 8 of 10 set tasks done, each step checked |
| Mail, calendar, reminders, memory | 3 | Live runs with real accounts | NEXUS's own | A week of daily use without a wrong entry |
| Coding agents and GitHub | 3.5 | Project names work for any user (change 298). Open: pull requests 133 to 135 merged; a week without a wrong status | NEXUS's own | No wrong "finished" in a week |
| Look and settings | 3.5 | Page with AI use and cost | bungeejump `usage.rs` | The page matches the providers' own numbers |
| Setup for a new user | 2 | An installer that needs no tools; first-run check | opensky's first run | A clean Windows machine: first command within 10 minutes |
| Size and memory use | 3.5 | A measured limit | NEXUS's own | Limit written down and checked in every release |
| Spoken answers | 4 | - | - | reached |

## Order

1. Remember steps that worked: built (294). Open: the live run of clicking.
2. Reading while you speak: built (293). Open: the owner's own voice.
3. Safety: built and tried on real buttons (295).
4. Pointing and drawing: built and tried live (299).
5. Larger tasks. Each task costs money; which AI service does the thinking can now be chosen (303).
6. Cost page, setup, camera questions. Camera pictures leave the laptop, so that one needs a yes first.

The wake word runs beside this: training happens on the server, no recordings come to the laptop.

## What is not promised

Close to 5 needs weeks of daily use, not code alone. Larger tasks depend on the model and its price.
