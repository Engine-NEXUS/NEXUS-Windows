# 315: Stars only with proof

Date: 2026-12-30. A review of records on a cloud machine. **Nothing was run live for it, and no star went up.**

## Why

The owner: no fake 4 stars; a 4 or 4.5 must be genuine. Nine of the 73 features had 4 stars, all marked "live". Each one was checked against its history, the
change notes, the [live proof ledger](../testing/live-proof-ledger.md) and the code as it is now.

## The bar used

4 stars need all of these. The numbers are a choice made for this review, so that every feature is judged the same way:

- run in the real app or in Windows itself, with date, number of tries and result written down
- about 10 tries or more, about 9 of 10 right, and they cover what the name of the feature promises
- the code has not changed so much since then that the run says nothing any more
- it works on the laptop today

## The nine with 4 stars: four stay, five go down

| Feature | Old | New | Proof found | What would earn 4 |
|---|---:|---:|---|---|
| Where is it: marks on the screen | 4 | **4** | 28 December, test copy: 30 of 32 questions in five programs, the place of each mark compared with Windows | has it; by voice still open |
| Open, close, focus apps | 4 | **4** | 12 November 5 of 5; 6 December open and close, after one misheard try; 21 December Notepad 7 of 7; 27 and 28 December closing and opening again all right | has it; new wordings (300) are only tested as text |
| Spoken answers online (Edge) | 4 | **4** | 12 November 11 of 11 replies; 6 December every line in the log, first sound about 240 ms; connection code unchanged | has it |
| Keep-awake | 4 | **4** | 20 holds and 38 releases in the log, none stuck; Windows itself reported both states; code unchanged | has it; hours on battery still open |
| Speech to text in the cloud (Groq) | 4 | **3** | Worked on 20 December. **Groq has refused the key since 26 December, so it does not work today.** In the voice test 1 of 2 commands was misheard | new key, then 20 commands by the owner, 18 right |
| Files by voice, with undo | 4 | **3.5** | About 8 steps in two runs (12 November, 6 December). The "26 of 26" of 28 December were questions before buttons, not files | 15 file commands in a test folder, with yes, no and undo |
| Cloudflare Worker | 4 | **3.5** | Four live answers in all: 3 on 6 December, 1 on 28 December | 10 questions, a sign-in and a pull request analysis |
| Command Hub (settings) | 4 | **3.5** | 31 of 33 checks on 6 December; 31 files changed since. The new pages were never opened in the app | open every page, change and reload one setting on each |
| Reverse engineer website or app | 4 | **3.5** | Six named websites read. The tour of the page, "this website" and desktop programs by voice were never run | 10 sites with the tour and 5 programs, by voice |

## The sixteen with 3.5 stars: twelve stay, four go down

| Feature | Old | New | Why |
|---|---:|---:|---|
| Speech to text on the laptop | 3.5 | **3** | The live runs used a clear computer voice. Of 407 real recordings, mostly from a far microphone, 48.9 % of the commands were understood (change 306). The owner was never counted in the running app |
| Ghost mode | 3.5 | **3** | A click in Ghost mode was never seen in the app; the 10 of 10 clicks were made by a test program. Planning has no working key |
| Start-up briefing, "where did I leave off" | 3.5 | **3** | All 4 start-up questions in the logs of 23 to 25 December closed before the answer was heard. The repair (282) worked once in the test copy; no real start was checked |
| Memory and battery use | 3.5 | **3** | The note said 263 MB. The last written count of everything is 629 to 638 MB (12 November), and the speech engine (about 395 MB) now runs because Groq refuses |

These stay at 3.5: call key, orb, command rules, main centre, dictation, window tiling, agent helper, memory core, maps, volume, project checks, GitHub by voice. For
the call key the note said Ctrl+Space was never pressed; the ledger has 11 of 11 presses, and that is added now.

## The new averages

| | Before | Now |
|---|---:|---:|
| All features ([table](../testing/feature-ratings.md), 72 with stars) | 3.10 | **3.03** |
| Features with 4 stars | 9 | **4** |
| NEXUS on the laptop, against [its rivals](../research/nexus-and-its-rivals-2026-12-30.md) | 3.23 | **3.15** |
| NEXUS, new code | 3.35 | **3.27** |

In the table of rivals, speech to text and size go from 3.5 to 3. Its three rows with 4 (safety, pointing, spoken answers) have proof and stay. The stars of the rivals are
still estimates; they were not checked again.

## Also changed

- `feature-ratings.mjs`: new `--tested <day>`. Before, a review would have written today as the day of the last test.
- Plan [313](../features/313-speech-and-clicking-to-4-5-plan.md): step S1 corrected (the filter of Windows is the cause, the microphone is not dead), and test V added: does that
  filter swallow the owner's voice?
- The old [four-star programme](../testing/four-star-programme.md) used another scale; it now says so at the top.

## Checked

On Linux, in the cloud, on the code of change 314 with the small repair below:

| Check | Result |
|---|---|
| Screen, Worker, Python, wake word tools (33 checks) | all passed; four needed the package `scipy`, which was missing at first |
| Rust library, in three parts | 4,662 passed, 1 failed, 59 left out |
| Other Rust test programs | 25 passed, 2 failed, 7 left out |
| Desktop, agent and setup checks (10) | all passed |
| Compile checks and unused-code list | red on Linux as before; they are made for Windows |

- **From change 314, repaired:** on Linux the compiler warned about one constant and two values of `mic_probe.rs` that only Windows uses. The warnings are gone; on Windows nothing changes. The
  unused-code list for Linux still names the two values, because it ignores such marks; the list that counts is the one for Windows.
- The one failure in the library is old: "check for windows updates" needs a table that only Windows has.
- **The two failures in `test_user_commands.rs` are not from 314.** "Analyse the pr of zync" is only understood when "zync" is in the list of the user's own projects, and this test never fills that
  list. With a made-up list that has the name, all 8 pass. So the test reads the user's real list on a laptop that has one. GitHub's Linux
  run stops before it; on Windows it was the only thing still red (library there: 4,714 passed, 0 failed). **Repaired:** the test brings its own made-up list and never reads the real one. The numbers in the
  table are from before this repair; now all 8 tests of that file pass.

## Not tested

- Nothing on the laptop. The features below 3.5 were not reviewed.
- The proof is what the notes say. Logs that exist only on the laptop could not be read.
