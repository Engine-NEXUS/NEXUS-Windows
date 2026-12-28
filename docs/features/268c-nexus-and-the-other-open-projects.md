# 268c: NEXUS and the open projects built after OpenAI's Skydive (2026-12-27)

Belongs to [plan 268](268-ghost-mode-without-waiting-plan.md). Row-by-row comparison with bungeejump: [268b](268b-nexus-and-bungeejump-compared.md).

**Newer, with Skydive, Benson and the Jarvis projects:** [NEXUS and its rivals](../research/nexus-and-its-rivals-2026-12-28.md).

Skydive is OpenAI's voice and screen helper in the ChatGPT app. More than twenty open projects copy the idea. Read here: the four that have code for
Windows and fit NEXUS best. The largest, [freefall](https://github.com/walidboulanouar/freefall), describes itself as macOS only and was left out.

| Project | Commit read | Licence | Written in | GitHub stars |
|---|---|---|---|---:|
| [bungeejump](https://github.com/yemcube/bungeejump) | `bec5979` | Apache-2.0 | Rust | 8 |
| [opensky](https://github.com/saadkamal/opensky) | `f52d97f` | MIT | JavaScript (Electron) | 9,059 |
| [DeskDive](https://github.com/lymvista/DeskDive) | `f7c2e6c` | MIT or Apache-2.0 | Rust | 6,623 |
| [OpenUltron](https://github.com/codeWithNitish01/OpenUltron) | `e19adac` | Apache-2.0 | Python | 5,185 |

## Rating, out of 5

**None of the four was run here.** Their stars are estimates from code and documents, 4 at most. NEXUS's come from its own ratings and live tests.

| Area | NEXUS | bungeejump | opensky | DeskDive | OpenUltron |
|---|---:|---:|---:|---:|---:|
| Wake by name, hands-free | 3 | 3 | none | 1.5 | 3 |
| Speech to text on this kind of laptop | 3.5 | 2.5 | 3.5 | 2 | 2.5 |
| Windows, apps and clicking | 3.5 | 3.5 | 4 | 3.5 | 3 |
| Larger tasks in several steps | 1.5 | 3.5 | 4 | 3.5 | 3 |
| Undo, repeat, remember steps | 3 | 3.5 | 3 | 1.5 | 1 |
| Safety and asking first | 4 | 3.5 | 4 | 3.5 | 3 |
| Pointing and drawing on the screen | 4 | 2.5 | 3.5 | 3.5 | 1 |
| Spoken answers | 4 | 1 | 2 | 2.5 | 3.5 |
| Mail, calendar, reminders, memory | 3 | 1 | 0.5 | none | 3.5 |
| Coding agents and GitHub | 3.5 | none | 1 | 3 | 1 |
| Look and settings | 3.5 | 3 | 4 | 2.5 | 3.5 |
| Setup for a new user | 2 | 3 | 4 | 3 | 2 |
| Size and memory use | 3.5 | 2 | 2.5 | 4 | 1.5 |
| **Average** | **3.2** | **2.5** | **2.8** | **2.6** | **2.4** |

NEXUS stands after changes 290 to 299 (before: windows 2.5, undo 1, speech to text 3, safety 2.5, average 2.7). Remembering steps ([294](../changes/294-steps-that-worked-are-remembered.md)) raises no star yet: it has not clicked anything on the real screen. The average depends on which areas are listed. The rows say more.

**Read again on 2026-12-28.** bungeejump: nothing new. opensky (86 commits, version 0.9.19): hears clearly better on newer Apple computers and accents a little better everywhere; its stars stay. DeskDive
(3 commits): finishes tasks of several steps in one go (+0.5) and no longer asks before each step (-0.5 for safety). OpenUltron (33 commits): repairs of
its connections. NEXUS, windows and clicking: 3 to 3.5, after 26 of 26 real button presses and every window command right in two live runs.

## What it says

- **Ahead of all four:** spoken answers, coding agents and GitHub.
- **Level with the best:** wake by name.
- **Ahead since change 299:** pointing and drawing (30 of 32 live).
- **Behind:** larger tasks, setup; half a star behind opensky in clicking and windows. This is the part Skydive is about.

## What to take, in this order

Taken on 2026-12-27: 1, 2 and 4 (changes [290](../changes/290-close-undo-and-do-it-again.md), [292](../changes/292-words-read-during-the-pause.md), [291](../changes/291-show-numbers.md)). What comes next: [plan 271](271-every-area-to-four-stars-plan.md).

A whole project cannot be dropped in: each is a complete app with its own microphone, window and settings, and two would fight over the microphone.
Single parts can be taken. Rust code goes in nearly as it is; JavaScript and Python have to be translated, with their tests as the guide.

| # | Part | From | Size | What the owner gets | How |
|---|---|---|---:|---|---|
| 1 | "close it", "close everything", "close the others", "undo", "do it again", "open it again" | bungeejump `reflex.rs`, `undo.rs` | 1,205 lines | 8 of 12 tested sentences do the wrong thing today; "close all windows" asks about shutting down | copy |
| 2 | Start recognising while you pause, and act at once when the command is complete | opensky `speech.js`, `complete.js` | 425 lines | The pause of 0.4 s and the recognition of 0.5 s overlap; gain not measured yet | translate |
| 3 | Remember steps that worked | bungeejump `memory.rs` | 207 lines | The second time needs no AI call | copy |
| 4 | "Show numbers", "click 2" | opensky `controls/numbers.js` | 194 lines | Clicking things without a readable name | translate |
| 5 | Page with AI use and cost | bungeejump `usage.rs` | 219 lines | See what each day costs | copy, new page |
| 6 | Questions through the camera | OpenUltron `vision_mode.py` | 172 lines | "What is this?" | translate; needs a yes, pictures leave the laptop |

Every part keeps NEXUS's own confirmations and needs a row in `THIRD_PARTY_NOTICES.md`.
