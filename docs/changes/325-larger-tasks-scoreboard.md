# 325: One honest scoreboard for larger tasks (2027-01-02)

Step 1 of [plan 324](../features/324-larger-tasks-to-4-stars-plan.md). Nothing NEXUS does has changed; now a script counts how well it reads.

## What was wrong

- A person judged the numbers in [note 323](323-larger-tasks-understand-more.md) by looking at the readings.
- They counted only what the larger tasks read. A sentence that another command takes first was never counted.

## What is there now

- 207 new sentences with the right answer beside each, written before any code read them: `src-tauri/tests/fixtures/larger_tasks/`. Every
  other one is open (104), the rest stay closed until step 6 (103, sha256 begins with `2d116c3cff611327`). 50 sentences of everyday talk beside them.
- `src-tauri/src/scoreboard.rs` sends each open sentence the way the orchestrator does (larger task, several commands, one command, nothing),
  turns what comes out into facts and compares. One fact too many, a false one, or a missing one without a word about it is **wrong**.
- The test fails when fewer are right or more are wrong than today. `NEXUS_SCORE_SHOW=1 cargo test scoreboard -- --nocapture` lists them all.

## The numbers of today

| 104 open sentences | Right | Not understood, and said so | Wrong |
|---|---|---|---|
| All | **41 (39 %)** | **33 (32 %)** | **30 (29 %)** |
| Taken by the larger tasks (44) | 27 | 7 | 10 |
| Taken by another command first (34) | 14 | 0 | **20** |
| Asked back, refused, or nobody took it (26) | 0 | 26 | 0 |

This is worse than the 13 % wrong of note 323, and it is the honest number. **Two of three mistakes come from the commands in front**, which take
the first step and lose the rest:

- "let Gurpreet know on slack that lunch is at one" becomes a WhatsApp message (sending still asks first);
- "play some music and open word" looks for a song called "some music and open word";
- "start a timer for ten minutes and open spotify" never opens Spotify, and does not say so;
- "rename notes.txt to ideas.txt in documents" makes the name "ideas.txt in documents";
- "go to amazon and find me a steel water bottle" searches Google;
- "close chrome, notepad and the calculator" is taken as one program.

Talk: 1 of 50 starts a larger task ("write your name on the form and give it to the lady"), 7 are taken by another command ("open your mouth
and say aah"). Both are only counted here.

## How fair the counter is

Every verdict was looked at by hand once. The first count was 32 / 32 / 40. The counter was then corrected where it was too strict ("open youtube
and look for ..." does work) and where it was too kind (the renamed file above counted as right). Two answers were corrected because the answer was
wrong: "if chrome is open close it" is closing Chrome, and a calendar entry has to be saved. No rule of NEXUS was changed.

The facts are what NEXUS **sets out to do**. Whether it then does it on the screen is the work of the simulators and of the Windows runs.

## Not tested

Nothing ran live, and no AI model was asked. All sentences are made up by the same hand. The stars stay at 3.0.
