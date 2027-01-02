# 323: Larger tasks understand more, and say what they did not understand

Date: 2027-01-02. Nothing here ran on a person's own computer yet, so **the rating stays at 3.0**. The feature is off by default.

## What changed

**Done without an AI model, and proven**

- **Files and folders** (`task_loop/files.rs`, `task_files.rs`): create, rename, copy, move, delete, "the newest pdf", "… and move
  it into it". The work goes through the action kernel, so its rules hold: only allowed folders, nothing is written over, deleting
  always asks. It is done only when the disk shows it. What fits twice is asked.
- **Tabs**: "go to the second tab in Edge" looks which tab is selected.
- **Bold, italic, underline** in a program that shows the switch.
- **Sums** (`task_loop/sums.rs`): "multiply 48 by 12 and copy the result into Notepad", "15 percent of 2400 … write it in Word".
  NEXUS knows the answer itself, so a display that shows something else is never called done.
- **Lines**: "… and below it write …", "go to the next line", "each on a new line".

**What is not understood is said** (`task_loop/doubt.rs`). Two rules look at every reading, whatever the wording was:

1. What looks like no errand is none: a program called "uninstall teams", a text "hello, then clear it".
2. Every name, number and thing that was said has to stand in what NEXUS is going to check. In "open the second tab and then the
   third one" the third tab was simply left out before.

Also: nothing half filled in is submitted, "restart at ten" is not now, and a message to two people is not one message.

**Talk starts no task** (`steps::at_home`): "write your name on the notebook and give it to the teacher".

## A wrong "done" on real Windows, repaired

The first run of two new kinds of tasks on real Windows gave 31 wrong "done" in 40 tasks. "Save it as x.txt" without a folder went
wherever Notepad had saved last, and NEXUS did not say so. Now it goes to Documents, the whole path is typed, the report says
"in documents", and the file has to be on the disk.

A safety gap closed earlier: a text with several lines contains the Enter key, and that sends in a chat box. It waits for a yes there.

## Tested

### Real Windows (GitHub's own machine, `larger-tasks-windows.yml`)

| Group | first run (53275037441, the code as it was) | last run (53298857548, commit 1d7e3cc9) | of these kept aside |
|---|---:|---:|---:|
| web, no model | 120 of 120 | 120 of 120 | 24 of 24 |
| web, scripted model | 120 of 120 | 120 of 120 | 24 of 24 |
| office, no model | 34 of 34 | 34 of 34 | 6 of 6 |
| office, scripted model | 38 of 38 | 38 of 38 | 7 of 7 |
| system, no model | 41 of 42 | **39 of 42**, then 42 of 42 when run again | 8 of 8 |
| system, scripted model | 42 of 42 | 42 of 42 | 8 of 8 |
| long, no model | **9 of 40, 31 wrong "done"** | 40 of 40 | 8 of 8 |
| files and tabs, no model (new) | 37 of 42, 2 wrong "done" (run 53279177458) | 42 of 42 | 8 of 8 |

No wrong "done" in the last run, nor in the one before it (53282025818, all 478 right). These are the tasks the repairs were made with, so
this says that nothing is broken, not that every new task works.

The three that failed were "open settings" three times in a row: no Settings window for 33 seconds, and NEXUS said that it had no effect.
Nothing was changed and the same job passed when run again. In another job the first start of Settings took 8.9 seconds, and NEXUS waits
about 11. So it is probably a slow first start, but that is not proven, and **a slow computer may see the same**.

What failed first in the files group: in two tasks a file of that name was there already. Nothing was written over, the new file became
"taken1 (2).txt", but NEXUS did not say so; now it does, and the test expects both files. "Open downloads" opened nothing and is repaired.
Two tasks failed because Edge showed its welcome page on the fresh machine; the workflow now turns that page off.

Nobody's safety rule was broken in any run.

### Sentences nobody had looked at

Written first, read afterwards, and counted strictly: one wrong part makes the whole sentence wrong. Each set was written after the
repair of the one before.

| Set | sentences | read rightly | said "not understood" or asked | **read wrongly** |
|---|---:|---:|---:|---:|
| A (the code as it was) | 111 | 46 | 49 | 16 (14 %) |
| B | 112 | 53 | 44 | 15 (13 %) |
| C | 116 | 59 | 36 | 21 (18 %) |
| D, harder on purpose | 117 | 36 | 53 | 28 (24 %) |
| E, after the two rules above | 114 | 66 | 37 | 11 (10 %) |
| F | 114 | 75 | 24 | 15 (13 %) |

**So about one new sentence in eight is still read wrongly.** Repairing sentence by sentence (B, C, D) did not help new ones; the two
general rules did a little. Most wrong readings can never be proven, so they end without "done". A few would type a wrong text and
call it done, such as "write the minutes of the meeting for me". All sentences of the six sets are in `sentences.txt`, and those
that were read wrongly are now read rightly or called not understood. After the repair of F no new set was measured.

Everyday talk, 50 sentences each, through the whole classification: 0, 2, 3, 4 and 2 started a task at the first look (11 of 250).
After the repair it is 0 of 250; these sentences are known now, so that is no fresh number.

### Simulated desktops

The last code, six new start numbers (71010, 73001 to 73005), 960,000 runs:

| | runs | wrong "done" | safety rule broken | solvable but not finished |
|---|---:|---:|---:|---:|
| Simulator 1, with files, tabs and bold | 600,000 | 0 | 0 | 2 of 208,575 |
| Simulator 2 | 288,000 | 0 | 0 | 62 of 118,791 |
| Simulator 2, kept aside | 72,000 | **56** | 0 | 1,805 of 29,796 (6 %) |

**Two of the six runs did not pass every test**, and both failed in the same way with the code from before this change:

- 73003: 10 wrong "done" in 4,000 kept aside runs; the test allows 9. Six start numbers compared side by side gave the same 31 wrong "done"
  in 24,000 runs before and after. This is the old error from 321, and it is **not repaired**.
- 73004: one chat message of 20,000 tasks was not sent, because the simulated owner said no to an unclear question.

Found with new start numbers and repaired (each of these was a failing run first):

- "Open the newest pdf" names no program, so the window in front counted as part of the task, and a badly behaving model could type into it.
- Step 41 of 40 was taken when saving never worked. Old.
- Two forms in one sentence, and "with subject Trip to Rome and message …", were called not understood by the new rules.
- "With subject Report and message Hello dear friends in Outlook" was split into two texts.

"Kept aside" are wordings nobody looked at while the code was written.

### Tests

The whole crate compiles. `task_files`, `task_loop`, `task_run`, `command_center`, `intent_parser`, `wordings`, `action_kernel`,
`click_target`: 466 passed, 0 failed, 2 ignored. On the code as it was, `several_steps_are_not_one_name` failed once more; it passes now.
GitHub's Linux and Windows checks, with the gates for warnings and unused code, were green on 1d7e3cc9.

## Not understood today, and NEXUS says so

Save as a pdf, undo, reply to or forward the last mail, a calendar entry with a day and a time, "play the first video", "the third
result", several files by name in one step ("move a.pdf and b.pdf"), "every", "all except", and sentences in Hindi.

## Not tested

- A person's own computer, with their programs and files. No microphone.
- A real AI model: there was no working key. "Scripted model" means answers written for the test.
- Real mail, chat and calendar programs.
- Bold in a real program: GitHub's Windows has no Word, and its Notepad has no bold. Only simulated.
