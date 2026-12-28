# NEXUS and its rivals, out of 5 (2026-12-28)

Short version. The long one, with the reasons, is in the NEXUS-PAPERS repository, `research/nexus-december-2026/14-nexus-and-its-rivals.md`.

**No rival was run here.** Their stars are estimates from code and documents, 4 at most (Skydive 4.5). NEXUS's stars come from its own ratings and live runs.

| Area | NEXUS 16 Dec | NEXUS now | Skydive | Benson | opensky | iCode Dive | DeskDive |
|---|---:|---:|---:|---:|---:|---:|---:|
| Wake by name, hands-free | 2 | **3** | none | 3.5 | none | none | 1.5 |
| Speech to text on this kind of laptop | 2.5 | **3.5** | 4.5 | 4 | 3.5 | 3 | 2 |
| Windows, apps and clicking | 2.5 | **3.5** | 4.5 | 4 | 4 | 3.5 | 3.5 |
| Larger tasks in several steps | 1.5 | **1.5** | 4.5 | 4 | 4 | 3.5 | 3.5 |
| Undo, repeat, remember steps | 1 | **3** | 1.5 | 3 | 3 | 2 | 1.5 |
| Safety and asking first | 2.5 | **4** | 4 | 4 | 4 | 4 | 3.5 |
| Pointing and drawing on the screen | 1.5 | **4** | 4.5 | 4 | 3.5 | 2.5 | 3.5 |
| Spoken answers | 4 | **4** | none | 3.5 | 2 | 3 | 2.5 |
| Mail, calendar, reminders, memory | 3 | **3** | 3 | 2 | 0.5 | 1 | none |
| Coding agents and GitHub | 3.5 | **3.5** | 2.5 | 1.5 | 1 | 3.5 | 3 |
| Look and settings | 3.5 | **3.5** | 4 | 4 | 4 | 3 | 2.5 |
| Setup for a new user | 2 | **2** | 4 | 4 | 4 | 3 | 3 |
| Size and memory use | 3.5 | **3.5** | 3.5 | 4 | 2.5 | 3 | 4 |
| **Average** | **2.5** | **3.2** | **3.1** | **3.5** | **2.8** | **2.7** | **2.6** |

The other six, next to NEXUS now:

| Area | NEXUS now | bungeejump | Pillow | OpenUltron | JARVIS (ankitjha67) | Jarvis (isair) | Dexter (sai2151672) |
|---|---:|---:|---:|---:|---:|---:|---:|
| Wake by name, hands-free | **3** | 3 | none | 3 | 3.5 | 3.5 | 2 |
| Speech to text on this kind of laptop | **3.5** | 2.5 | 3 | 2.5 | 3 | 3 | 1.5 |
| Windows, apps and clicking | **3.5** | 3.5 | 3 | 3 | 3 | 1 | 1.5 |
| Larger tasks in several steps | **1.5** | 3.5 | 3.5 | 3 | 3 | 2 | 0.5 |
| Undo, repeat, remember steps | **3** | 3.5 | 3.5 | 1 | 3 | 1 | none |
| Safety and asking first | **4** | 3.5 | 4 | 3 | 4 | 2 | 1 |
| Pointing and drawing on the screen | **4** | 2.5 | 2.5 | 1 | none | none | none |
| Spoken answers | **4** | 1 | 3 | 3.5 | 3.5 | 3.5 | 0.5 |
| Mail, calendar, reminders, memory | **3** | 1 | 4 | 3.5 | 4 | 3 | none |
| Coding agents and GitHub | **3.5** | none | 1 | 1 | 1 | 1 | none |
| Look and settings | **3.5** | 3 | 4 | 3.5 | 3.5 | 3 | 1.5 |
| Setup for a new user | **2** | 3 | 2 | 2 | 2.5 | 3.5 | 2 |
| Size and memory use | **3.5** | 2 | 2.5 | 1.5 | 1.5 | 1.5 | 4 |
| **Average** | **3.2** | **2.5** | **2.8** | **2.4** | **2.7** | **2.2** | **1.1** |

- "NEXUS 16 Dec" is the state before changes 285 to 303.
- "none" counts as 0. Over the rows it really offers, Skydive reaches 3.7.
- JARVIS and Jarvis are two different projects. No strong project is called Dexter; the one here opens and closes apps by voice.

## What it says

- **NEXUS went from 2.5 to 3.2** in twelve days. Six of thirteen rows moved, most of all undo (1 to 3), pointing (1.5 to 4) and safety (2.5 to 4).
- **Ahead of all:** spoken answers. **Level with the best:** safety, coding agents and GitHub.
- **Far behind:** larger tasks (1.5) and setup for a new user (2).
- **[Benson](https://github.com/kenveroworks/benson) is ahead of NEXUS overall (3.5).** It is new in this list, runs on Windows as one download, and is under the MIT licence, so its parts
  can be used.
- Skydive is the best at working on the screen. It is paid and sends the screen to a server. It runs on Windows since 18 December.

## New look on 29 December, after the three cloud sessions

Nothing in the table above changed: everyday wordings (300), the AI cost page (301) and the core of larger tasks (302) are built, but not merged and not run live. When 302 is connected, larger
tasks can go from 1.5 to 3 and the average from 3.2 to about 3.3. That is an estimate. Numbers and state: [handover](../history/handover-2026-12-29.md).

## Next

1. Larger tasks: look, act, look again (change 302: the core is built, on branch `claude/larger-tasks`; connect it and run it live).
2. Setup: one installer that works without a key.

With both done the average would be about 3.6. Older tables: [268b](../features/268b-nexus-and-bungeejump-compared.md),
[268c](../features/268c-nexus-and-the-other-open-projects.md), [Skydive, 48 features](skydive/04-nexus-vs-skydive-stars-2026-12-16.md).
