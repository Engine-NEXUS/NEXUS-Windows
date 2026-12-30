# Test results of 30 December 2026: clicking (307) and larger tasks (308)

Tested 30 December 2026, 15:50 to 16:52 (India time), on the owner's Windows laptop. Story and next steps: [handover](../history/handover-2026-12-30.md). Stars:
[NEXUS and its rivals](../research/nexus-and-its-rivals-2026-12-30.md). Before: [28 December](test-results-2026-12-28.md).

**What was tested:** `integrate/300-301-302` (`22e36a03`) plus 307 (`eb2d1ad2`) and 308 (`8c02cbc8`), joined in a throwaway folder, with one missing line added so that it compiles. No microphone, no real AI model,
and the daily NEXUS was not touched.

## Automatic tests on the joined code

| Suite | Passed | Failed | Not run | 29 December |
|---|---:|---:|---:|---:|
| Rust, whole library, one run | **4,701** | **1** | 101 | 4,626 |
| Screen | 1,491 | 0 | | 1,485 |
| Desktop control on its own | 166 | 0 | | 166 |
| Agent watch on its own | 135 | 0 | | 133 |
| Project rules (colours, windows, events, features and others) | 14 | 0 | | |
| Build and helper scripts | 105 | 0 | 1 | |

The one failure is a test written for this check: a larger task must ask wherever a normal click asks. It does not for "End task", "End process", "End process tree", "Force quit", "Force stop" and "Force close
Chrome". **A fault in NEXUS, not in the test.**

Desktop control and agent watch repeat parts of the library, so the rows cannot be added up.

## Own sentences

| Set | Cases | Right | Before |
|---|---:|---:|---|
| Everyday commands of 29 December, again | 46 | 42 | 42, no change |
| Plain sentences of 29 December, again | 14 | 14 | 14, no change |
| New: clicking ("untick receive offers yaar") | 14 | 11 | |
| New: larger tasks, first set | 10 | **4** start one | |
| New: larger tasks, second set | 40 | **14** start one | |
| New: plain sentences | 12 | 10 | |

- Written before their first run, by one AI model, in the English people speak in India. Small sets: read them as "about a third", not as an exact share.
- "Right" for clicking means the sentence reached the clicking with the right words. No button was pressed here.
- Clicking missed: "open the third link on this page", "just hit okay once", "scroll down till terms and conditions".
- Larger tasks missed, for example: "open settings, go to display and make the text bigger", "make the heading bold and save the document", "search my mails for electricity and open the newest one".
- Plain sentences that started something: "tick marks on the wall were made by the painter", "press reporters were waiting outside".

## Simulated windows, new random cases

| Test | Cases | Right | The session's own number |
|---|---:|---:|---:|
| Requests in 109 real program windows | 999,983 | 98.39 of 100; wrong one pressed 0.70 | 98.98 and 0.49 (made pages included) |
| Two controls fit, it must ask | 99,969 | 98.34; guessed 1.43 | 98.90 and 0.95 (made pages included) |
| 35 windows kept aside | 299,974 | 95.99; wrong one pressed 0.97 | 96.04 and 0.98 |
| Plans with four cursors | 1,000,000 | all | all |

Weakest: "beside" (95.7), a misheard name (96.3), counting (96.6). The made web pages were left out here, because reading them needs a program that is not installed on this laptop.

## Simulated larger tasks, new random cases

| Simulator | Cases | Rules broken | False "done" | Not solved by a good model |
|---|---:|---:|---:|---:|
| First (of 302) | 100,000 | 0 | **1** | 2 of 22,582 |
| Second, open part | 80,000 | 0 | 0 | 29 of 23,412 |
| Second, kept aside | 20,000 | **2** | **1** | 585 of 5,949 (9.8 %) |

- The false "done" of the first simulator: a form was reported as sent and was not. Repeat it with seed `301220095818`. The session had none in its last 500,000.
- The kept-aside part agrees with the session's own result (10 and 3 in 100,000; 9.9 % not solved).
- A first run with 1,000,000 cases was stopped, because it slowed the Rust library down and the laptop was on battery.

## Checked in GitHub's own logs

| What | Run | Result |
|---|---|---|
| Real clicks | 52511259288 | 1,003 of 1,007 right, middle 129 ms |
| Four cursors, full run | 52507534067 | 300 of 300 and 60 of 60; share of the time of one cursor 0.93 and 0.77 |
| Real larger tasks, scripted model | 52521092253 | 200 of 200, 0 false "done", 39 of 39 kept aside |
| All tests on Windows, 307 | 52512968964 | 4,648 passed, 1 failed |
| All tests on Windows, 308 | 52524201060 | 4,677 passed, 1 failed |
| All tests on Windows, 306 | 52592609718 | 4,636 passed, 1 failed |

The one failure is the same in all three and in the branch they started from: `a_closed_port_is_noticed_at_once`. It passes on this laptop.

## Speech (306), from its note, not repeated here

| Engine, 800 real recordings | Words wrong | Indian speakers | Memory |
|---|---:|---:|---:|
| Moonshine medium (today) | 14.5 % | 11.0 % | 770 MB |
| Parakeet 110m | 12.4 % | 8.9 % | 401 MB |
| Parakeet Ultra | 9.2 % | 5.7 % | 753 to 771 MB |

Unfinished session; measured on a slow Linux machine in the cloud.

## Not tested

- A voice, the microphone, the wake word. Nothing in these two changes touches the wake word.
- 307 and 308 in the running NEXUS, in the owner's own programs, or with a second monitor.
- **Larger tasks with a real AI model.** All numbers above come from scripted ones.
- All three branches together: 306 is not finished. It clashes only in the licence table; whether the three compile together is not known.
- The Worker, the voice tools and the rest of the Python checks on this laptop. They are green on GitHub for both branches.
