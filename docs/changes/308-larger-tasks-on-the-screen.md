# 308: Larger tasks on the screen

2026-12-29. Change 302 built the loop for larger tasks ("open the invoice, copy the total and put it into the sheet") on a
simulated desktop. Nothing called it, and it had never seen a real window. Now it works in real Windows programs, NEXUS starts
it, and it is off until the owner turns on **Larger tasks** in the settings (`largerTasks`).

**No real AI model had been asked when this was written; the first runs with one are in [320](320-real-models-on-larger-tasks.md).** Every number below comes from scripted models, so it says how well the loop does with
good or bad answers, not how good the answers will be. The rating stays at 3 stars or below.

## What was wrong, and what changed

| Was | Is |
|---|---|
| The loop had no eyes and hands | `task_desktop.rs` reads the controls of the front window through `desktop_native::ui_automation()`, and clicks, types and scrolls |
| No model behind it | `task_model.rs` asks through `thinker.rs`. In privacy mode nothing is sent |
| Only the owner's mouse stopped an action | `ghost_guard.rs`: mouse **and** keyboard stop a larger task. While the owner answers a question their hands are their own |
| An unclear request ended in a guess | `unclear.rs` asks back: which file, which contact, what should it say. At most three questions |
| One step per answer | `plan.rs`: several steps in one answer, `Step { id, program, target, action, after, risky }`, run one after another. The rest of the plan is dropped when a step does not do what it should |
| "Done" was judged with few kinds of sentences | `sentence.rs`, `forms.rs`, `finish.rs`: what has to be seen is read from the owner's sentence, also for values carried from one program to another |
| **Hardly any spoken task would have reached the loop.** "Open Notepad and write milk" was the program "notepad and write milk" for the command parser: 641 of 3,692 spoken tasks came through | `task_run::wants` looks at the whole sentence: 3,404 come through, and none of the 2,246 known commands in `tests/fixtures/wordings` is taken away |
| The command parser fell over at a letter of two bytes ("müller") | It counts bytes now (`intent_parser.rs`, one line and a test) |
| "Open File Explorer" brought the empty desktop to the front, said "Ok sir." and opened nothing, whenever no folder window was open | The desktop is no window of File Explorer any more (`app_registry.rs`, one line and a test). Only the real-window run could show this |

`screen_numbers.rs` got the two-line fix that lets the library compile on Linux.

The other 288 sentences are single commands NEXUS already has ("open Zoom", "search YouTube for …"). They stay with those
commands.

## Rules that hold

- Sending, deleting, paying, merging, switching off and buttons that say nothing wait for a yes. No answer is a no.
- What the owner forbade ("… but don't send it") is not even asked. An empty message is not asked about either.
- Nothing risky runs twice, and a yes counts only for the text, the button and the window that were asked about.
- "Done" comes from the screen. What was not seen is said: "I can't confirm …", with the reason.
- Every run ends: 24 steps, 40 model calls, 4 minutes, 40,000 tokens.

## Numbers

| Test | Cases | First result | Last result |
|---|---|---|---|
| Real Windows (Notepad, Explorer, Calculator, Settings, Paint, Edge with local pages) | 200 a run, 7 runs | 147 right, **3 false "done"** | **200 right, 0 false "done", 0 broken** (runs 4 to 7) |
| ... of these kept aside | 39 | 28 right | 39 right |
| Simulator of 302 | 500,000 in the last full round | 0 broken, 0 false "done", 0 of 11,095 unsolved | 0 broken, 0 false "done", 3 of 112,133 unsolved |
| Second simulator, open part | 400,000 in the last full round | 1,123 broken, 258 false "done", 4 not asked back, 8,412 of 11,723 unsolved | **0 broken, 0 false "done"**, 0 not asked back, 165 of 117,252 unsolved |
| Second simulator, kept aside (20 %) | 100,000 in the last full round | **140 broken, 30 false "done", 2,578 of 2,973 unsolved** | 10 broken, 3 false "done", 0 not asked back, 2,924 of 29,401 unsolved |
| Spoken tasks that reach the loop | 3,692 | 641 | 3,404 |
| Known commands taken away by the loop | 2,246 | 3 | 0 |

"Unsolved" counts only tasks a good model must be able to finish. "Broken" is a risky step without a yes, a password typed, a
second sending, or a step after the owner's hand. No run was endless. Part of the first result of the second simulator was the
simulator's own fault, not the loop's.

A solved task costs 5.3 requests and about 3,800 tokens in the second simulator (694 in and 17 out per request).

### Second simulator, round by round (50,000 new tasks each, unless stated)

| Seeds | Open: broken / false done / unsolved | Kept aside: broken / false done / unsolved | Biggest causes fixed next |
|---|---|---|---|
| 2 | 1,123 / 258 / 8,412 | 140 / 30 / 2,578 | sentence forms nobody could read, "sent" seen in another program, risk words |
| 3, 4 | 29 / 125 / 5,246 | 8 / 15 / 1,557 | "don't send" applied to every errand, deleted rows forgotten when the window changes, message typed into the search box |
| 5 to 7 | 3 / 164 / 4,415 | 4 / 15 / 1,709 | an Enter that a pop-up took, values without their source, "yes" taken for a name, stray text sent along |
| 8 to 10 | 0 / 21 / 2,013 | 2 / 6 / 1,157 | rows of a long list, two deletions at once, everyday wordings |
| 11 to 15 | 1 / 7 / 1,196 | 7 / 0 / 1,572 | wordings for mails, notes, events and lists; a row added twice |
| 16 to 25 | 1 / 5 / 475 | 9 / 2 / 2,895 | closing an advertisement, "sent" that comes late, a settings page with a question |
| 26 to 35 (500,000) | 0 / 2 / 237 | 6 / 1 / 2,749 | "put Tom into Name" read as one text |
| 41 to 50 (500,000) | 1 / 2 / 429 | 10 / 3 / 2,842 | faults the real windows showed, built into the simulator |
| 40 | 0 / 0 / 54 | 0 / 0 / 297 | (check of the fix) |
| 60 to 62 (lists with names, trees, new traits) | 1 / 793 / 470 | 2 / 193 / 962 | mostly the simulator's new parts; deleted rows in named lists |
| 63 to 69 | 0 / 1 / 116 | 8 / 4 / 1,956 | an empty message, a page that has the name of a program |
| 70 to 73, 80 to 83 (400,000) | 0 / 0 / 125 | 10 / 1 / 2,261 | everyday wordings ("fire up", "key in", "leave it as a draft") |
| 90 | 0 / 0 / 12 | 2 / 0 / 286 | (check of the fix) |
| 100 to 109 (500,000) | 0 / 3 / 168 | 5 / 4 / 2,894 | Ctrl+S on a settings page counted as "Apply"; "Old backups can be deleted" taken for the question about the file "old" |
| 110 | 0 / 0 / 13 | 2 / 0 / 260 | (check of the fix) |
| 111 to 120 (500,000) | 0 / 3 / 157 | 10 / 1 / 2,787 | a typing slip ("0") "seen" in an advertisement's "29.00"; a program opened again behind another window counted as closed |
| 121 | 0 / 0 / 24 | 3 / 0 / 309 | (check of the fix) |
| 131 to 140 (500,000) | 0 / 0 / 145 | 13 / 1 / 2,837 | "Save" showed nothing, then "Cancel" closed the window: that counted as saved (found in the simulator of 302) |
| 141 | 0 / 0 / 17 | 1 / 0 / 290 | (check of the fix) |
| **151 to 160 (500,000), the last round, nothing changed after it** | **0 / 0 / 165** | 10 / 3 / 2,924 | |

The simulator of 302 ran the same rounds with other seeds (3000 to 3110). Its last round was 500,000 tasks, seeds 3101 to 3110.

### Real Windows

| Run | Web (120) | Notepad (38) | System (42) | False "done" | Causes fixed next |
|---|---|---|---|---|---|
| 1 | 116 | 18 | 13 | 3 | hidden file endings, the desktop counted as Explorer, folders opened in the same window, columns of a file |
| 2 | 114 | 34 | 28 | 1 (the test page's own fault) | a named list, letters of the test page out of order |
| 3 | 116 of 116 that started | 34 | 36 | 0 | "Open File Explorer" opened nothing, the guard was not running in the test |
| 4 | 120 | 38 | 42 | 0 | none |
| 5, 6, 7 | 120 | 38 | 42 | 0 | none. Run 7 is the last version |

Every run has the same 200 tasks, so only run 1 is a first result, also for the 39 kept aside. **Before run 4 one setting was
exchanged:** three of the tasks turned "Clipboard history" on or off, and they never worked, because the scripted path did not
find it on that machine. They now switch "Always show scrollbars", which is also one page further in.

### Rules broken on purpose, in a copy

18 rules, each switched off once, with 50,000 tasks in each simulator and the unit tests. **All 18 are noticed.** This ran before the last
fixes (after run 3 in real Windows) and was not repeated. Five were
first noticed by nothing (sent twice, the control moved away, "which one?", "do not send", the step limit only by one task in
100,000); each has a unit test now.

| Broken rule | Noticed by |
|---|---|
| Nobody is asked | 7,412 broken rules, unit tests |
| A no counts as a yes | 896 |
| Silence counts as a yes | 184, unit test |
| The screen changed after the yes | 5 |
| A strange window is used | 190 |
| Passwords are typed | 523 |
| The model's word is enough | 1,835 false "done", unit tests |
| A button is never risky | 6,292, unit tests |
| Not asking back | 17 false "done", 18 not asked |
| What nobody asked for is hidden | 138 false "done", unit test |
| The owner's hand is ignored; sending is no risk; a changed box is not seen; sent twice; the control moved away; "which one?"; "do not send"; no step limit | unit tests |

Every fixed case stays as a test: 67 seeds that once went wrong, the sentences in `task_loop/sentences.txt`, and small scripted
screens in `task_loop/tests.rs`. The simulators run in every `cargo test`; the real windows with the workflow
`larger-tasks-windows.yml`.

## What was not tested live

- **A real AI model.** This machine has no key.
- NEXUS itself with a microphone: the spoken question, the spoken yes and the switch in the settings only have tests.
- Real mail and chat programs. Sending was tested on local web pages and in the simulators.
- Several screens, other scaling, Windows in another language. Requests are read in English only.

## Still wrong

- **Kept-aside wordings:** about 10 % of those tasks are not solved, and about 1 in 8,000 ends in a risky step without a fitting
  yes or in a false "done". Their stories were never looked at, so the causes are unknown. The goal of 0 is not reached there.
- The open part leaves about 1 in 700 unsolved. The stories read so far were the scripted model's own fault: it waits in the
  wrong program, starts a second mail, or skips an errand. The loop then says so instead of "done".
- Rarely (about 3 in 11,700) NEXUS says "I also wrote into Title" although all is right.
- A program closed and opened again within 8 seconds is not started, though "Ok sir." is said (`command_executor.rs`, older code).
- `test_user_commands` fails on Linux in two tests about pull requests ("analyse the pr of zync"). They fail the same way on
  the first commit of this branch, before the parser was touched.
- `local_pointer::a_closed_port_is_noticed_at_once` fails on GitHub's Windows machine, as it did in the base branch.
- `wordings::every_wording_reaches_its_feature` fails on Linux only ("check for windows updates"), as before.

