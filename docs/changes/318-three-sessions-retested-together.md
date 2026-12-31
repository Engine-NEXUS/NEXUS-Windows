# 318: The three cloud sessions retested together, and NEXUS beside its rivals

Date: 2026-12-31. Branch `integrate/307-308-fgxgn5`. **Nothing ran on the owner's laptop, with a microphone or with a real AI model. No star went up.**

## What changed

- Speech to text (306) is joined with clicking (307), larger tasks (308) and the test repairs (315 to 317). `main` has 307 and 308 but **not 306**.
- Two conflicts: one line of `THIRD_PARTY_NOTICES.md`, and the test helper of 317 stays instead of the older one.
- `desktop-live-windows.yml`: the thousand real clicks and the four cursors can be started by hand on any branch. Before, only a push to the branch of 307 did it.

## Retest of the joined code

| Session | Test | Where | Result |
|---|---|---|---|
| All | Every program test | GitHub Windows | **4,761 passed, 0 failed**, 111 skipped |
| All | Every program test | Linux, here and on GitHub | 4,710 passed, 0 failed, 67 skipped |
| All | Keyboard and window commands on a real desktop | GitHub Windows | 15 of 15 |
| 307 | Real clicks in Edge, a form, Calculator, Explorer, Paint, Settings | GitHub Windows | **1,005 of 1,006** |
| 307 | Four cursors in real programs | GitHub Windows | 300 of 300, and 60 of 60 in slow programs |
| 307 | 99,998 new random clicks in copies of real windows | here | 98.39 % right, 0.7 % pressed a wrong control |
| 307 | 100,000 new random plans with four cursors | here | no mistake |
| 308 | The 200 tasks in real programs, scripted model | GitHub Windows | **200 of 200**, no false "done" |
| 308 | 36,000 new random tasks, first simulator | here | no rule broken, no false "done" |
| 308 | 18,000 new random tasks, second simulator | here | 14,400 open ones: 0 broken. 3,600 kept aside: **1 broken rule**, 92 of 1,041 not solved |
| 306 | Its own tests, in the program tests above | both | all pass |

The one wrong click is the known one ("click the second summer link": it asks, though the sentence is clear).

**Not repeated for 306:** the 22,124 recordings are not in git and were not downloaded again. Its last numbers stay: 50.9 % of real spoken commands understood with
today's engine, 61.2 % with Parakeet Ultra.

**Still not reached:** 97 of 100 spoken commands; four cursors in half the time (0.96 of it in quick programs, 0.75 in slow ones); no broken rule among the tasks kept aside.

## The rebuild

The Windows installer of the joined code was started on GitHub (run 53017620329). It succeeded: setup program
98.3 MB, MSI 118.4 MB, 35 of 35 checks of a silent install and uninstall. It does not contain the repairs of 319.

The copy on the laptop was not touched: no computer was connected to this session.

## Beside the rivals

[Table, method and stars](../research/nexus-and-its-rivals-2026-12-31.md). For the first time two rivals were run and not only read.

## Faults found in NEXUS, not repaired here

**Repaired in [319](319-wrong-commands-repaired.md).** That note also corrects one line below: "Open Spotify and then open Discord" was no fault.

Each sentence was given to the command parser as text. What the running program then says was not seen.

| Said | What NEXUS makes of it |
|---|---|
| "Go to sleep" | looks for a program called "sleep" |
| "Undo that" | takes back only file actions, not typing |
| "Open Spotify and then open Discord" | one program with a long name (larger tasks would split it, but they are off) |
| "Find the word invoice on this page", "find on this page" | a web search |
| "Press alt tab" | looks for a button "alt tab" |
| "Press the left arrow key" | the keys "the", "left", "arrow", "key" |
| "Open a fresh tab" | looks for a button "a fresh tab" |
| "Type my name is Ravi then press enter" | types "then press enter" too; opensky does the same |
| "Show me how to add a printer", "show numbers on everything I can click" | opens a program of that name |
| "Tell me when the download is done" | watches a coding agent called "download" |
| "Save that as a skill called morning setup" | stores a memory |
| "Move the screenshots, not the videos" | moves the screenshots **into** Videos |

## Not tested

- NEXUS as a running program with a voice. The microphone repair (314) has still never run in it.
- A real AI model: the Groq key stored for this cloud environment is refused as invalid.
- Parakeet Ultra on Windows.
