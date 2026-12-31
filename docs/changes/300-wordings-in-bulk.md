# Wordings in bulk: any everyday wording of a command reaches its feature

## What was wrong

The grammars knew their commands in the wordings somebody had written down. A blind test showed how little that is: of
2,343 sentences nobody had looked at, 28.6 % reached the right feature. Mostly NEXUS did not understand; sometimes
it did something else ("take all windows down" was a shutdown, "text books are heavy" sent a WhatsApp message).

## The test

- 9,918 distinct sentences, written before the rules were read: 7,647 commands in 18 areas and 2,271 sentences that only
  mention a command word. They are made from patterns filled with made-up names, Indian cities, companies and apps: Indian
  English first, some Hindi in Latin letters, other accents, and misheard versions as speech-to-text writes them.
- Split by pattern groups into a part that could be read while fixing (70 %) and a held-out part (30 %) that was only counted.
- "Right" means the right feature **and** the right value: the volume, the name, the day, the pull request number.

## The numbers

| | Seen: before | Seen: after | Held out: before | Held out: after |
|---|---|---|---|---|
| Volume | 29.0 % (126/435) | 99.5 % (433/435) | 29.7 % (57/192) | 99.5 % (191/192) |
| Brightness | 25.9 % (84/324) | 99.7 % (323/324) | 34.8 % (48/138) | 100.0 % (138/138) |
| Apps | 24.0 % (72/300) | 99.0 % (297/300) | 13.2 % (19/144) | 93.8 % (135/144) |
| Windows | 25.0 % (75/300) | 98.3 % (295/300) | 17.6 % (28/159) | 98.1 % (156/159) |
| Music | 36.4 % (117/321) | 99.1 % (318/321) | 27.8 % (45/162) | 95.7 % (155/162) |
| Timers and alarms | 22.4 % (76/339) | 100.0 % (339/339) | 27.3 % (41/150) | 94.7 % (142/150) |
| Reminders | 16.0 % (45/282) | 100.0 % (282/282) | 17.4 % (23/132) | 93.2 % (123/132) |
| Calendar | 29.9 % (70/234) | 100.0 % (234/234) | 22.5 % (25/111) | 93.7 % (104/111) |
| Email | 25.6 % (46/180) | 100.0 % (180/180) | 29.0 % (27/93) | 96.8 % (90/93) |
| WhatsApp | 35.2 % (112/318) | 99.7 % (317/318) | 28.1 % (32/114) | 90.4 % (103/114) |
| Files | 34.1 % (86/252) | 99.2 % (250/252) | 31.0 % (40/129) | 94.6 % (122/129) |
| GitHub and pull requests | 17.9 % (50/279) | 99.3 % (277/279) | 15.9 % (22/138) | 93.5 % (129/138) |
| Coding agents | 46.7 % (64/137) | 97.1 % (133/137) | 33.3 % (31/93) | 96.8 % (90/93) |
| Dictation | 31.2 % (87/279) | 99.6 % (278/279) | 38.5 % (52/135) | 93.3 % (126/135) |
| Ghost mode | 58.3 % (189/324) | 100.0 % (324/324) | 55.3 % (63/114) | 100.0 % (114/114) |
| Places and routes | 41.4 % (113/273) | 100.0 % (273/273) | 51.0 % (52/102) | 95.1 % (97/102) |
| Weather | 19.4 % (53/273) | 100.0 % (273/273) | 22.0 % (27/123) | 92.7 % (114/123) |
| Screen analysis | 47.3 % (142/300) | 100.0 % (300/300) | 34.2 % (39/114) | 96.5 % (110/114) |
| **All features** | 31.2 % (1607/5150) | 99.5 % (5126/5150) | 28.6 % (671/2343) | 95.6 % (2239/2343) |
| plain sentences | 42.7 % (734/1717) | 99.7 % (1712/1717) | 40.8 % (318/780) | 95.9 % (748/780) |
| with words around ("kindly ...", "... no?") | 28.1 % (842/2994) | 99.6 % (2981/2994) | 24.8 % (335/1350) | 95.5 % (1289/1350) |
| misheard | 7.1 % (31/439) | 98.6 % (433/439) | 8.5 % (18/213) | 94.8 % (202/213) |
| Mentions that must do nothing | 96.9 % (1580/1631) | 99.6 % (1625/1631) | 96.4 % (617/640) | 97.5 % (624/640) |

Risky actions (send, delete, merge, approve, shut down, restart) reached from a sentence that only mentions one:
**14 before and 0 after** in the seen part, **5 before and 0 after** in the held-out part. Other harmless actions from a
mention: 51 to 6 and 23 to 16. Wrong actions from a real command: 291 to 13 and 178 to 22.

Three wordings have no feature behind them and are not counted in the table: writing an email, maximising an app by its
name, and giving work to Copilot or Kiro (not in the agent registry). There is nothing to reach yet.

### How far to trust the held-out number

It was never read, but it was counted many times, and its counts decided which area to work on next. That makes it a little
too friendly. Patterns written new during the work, scored on their first run, are the harder test:

| New sentences, first run | Right |
|---|---|
| dictation, weather, calendar, timers in unusual words | 83.9 % |
| reminders, coding agents | 76.7 % |
| apps, songs (24 "settings" sentences were counted wrong by a label only) | 76.0 % |
| routes, email | 83.2 % |
| last list, after the rules were almost final: 123 commands of all areas | 79.7 % (and none of 40 mentions acted) |

So for wordings nobody thought of, expect about four of five, not 95 of 100. Of the 104 held-out
commands that still go wrong, 22 do something else; the rest are not understood.

### Corrections to the scoring

These were made after the first count and apply to before and after alike: a folder counts as a created file item; a
reminder without a clear time is right when NEXUS asks for the time; "my brother" is "brother"; classes on a day may show the
timetable; the day of a calendar question must be exact.

## What changed

- `rephrase.rs` and the new folder `rephrase/`: rules that look at the whole sentence instead of a list of sentences.
  `shape.rs` turns word orders round ("volume down do", "chrome, open it"), `when.rs` reads times, `closed.rs` handles
  requests without a name: every word must belong to the request, one foreign word and it is none. `named.rs`, `repo.rs`,
  `files.rs` and `sent.rs` handle requests with a name, a file or a message; `heard.rs` repairs misheard command words, and
  only when the result is a complete request. `mention.rs` refuses a sentence that only talks about something.
- `intent_parser.rs` (narrow): a sentence that is clear as a whole goes before the grammars that take any words. "Show
  desktop" goes before a shutdown read out of "windows down".
- `typing_request.rs`: more ways to ask for dictation. `mode_intent.rs`: "used" and "user" no longer start a mode.
- Calendar: a weekday, this week, the weekend and the day after tomorrow are now read out. Before, every day but
  tomorrow was read as today.
- `coderabbit_phrases.rs`: "ask claude to review the code in this project" is work for the coding agent, not a look at the
  pull request on the screen.
- `intent_parser.rs`: the pattern that looks for a website name was compiled again for every sentence, half of the time
  the whole parser took. It is compiled once now.
- File commands: "the exam timetable file" is a file, although "timetable" is not.

## Still wrong or left alone on purpose

- "Don't shut down" and "don't restart" cancel a planned shutdown. That is harmless, but counted as wrong.
- "I am in the mood for ...", "let's play ..." and "put ... on" do not start a song: they are also said about cricket and the
  kettle. "What did Suresh say" alone is not taken as a WhatsApp question.
- "Play time is over" still starts music, and "the lanes merge near the bridge" still searches for a place.
- "Close this" closes the alert, "open teams" opens Microsoft Teams, "start up spotify" opens the player, as before.
- Weakest in the held-out part: WhatsApp (90.4 %), weather, reminders, dictation, GitHub and calendar (93 % each).

## Tested

- Speed of the whole router for one sentence, optimised build on the Linux test machine, base and new measured in turn:
  0.94 ms before and 0.33 ms after on average, 1.6 ms and 0.9 ms for a sentence of 32 words. No model, no network call.
- `tests/fixtures/wordings/bulk.txt`: 572 of the sentences (432 commands and 140 mentions, 70 of those written later; none from the
  held-out part), checked
  by `every_wording_reaches_its_feature`. The full set is not in git.
- All Rust tests on Linux with `--test-threads=1`, in parallel parts, and `node scripts/ci-local.mjs --fast`, both on this
  branch and on the unchanged base: see the end of this note.

## Not tested live

This was written and tested on Linux, as text. There was no voice, no microphone, no speech-to-text, no Windows, no
screen, no WhatsApp and no Google calendar. The misheard sentences are guesses at what speech-to-text writes. The new
calendar days were tested as date calculations only, never against a real calendar. Ratings were not changed.

## Result of the checks

| Check | This branch | Unchanged base |
|---|---|---|
| Rust library tests | 4,436 pass, 0 fail, 54 ignored | 4,417 pass, 0 fail, 54 ignored |
| Rust integration tests | 21 pass, 0 fail, 7 ignored | 21 pass, 0 fail, 7 ignored |
| ci-local --fast: frontend, worker, voice, python, desktop, agents, setup | 41 of 41 pass | 41 of 41 pass |
| ci-local --fast: Rust compile checks and dead-code list | 4 of 4 fail | the same 4 fail |

The four Rust checks of `ci-local.mjs` are made for Windows: on Linux the code that only Windows uses counts as unused, and
`dev_tools/ocr_probe.rs` needs the Windows crate. The full list of unused code has 866 entries on Linux and is the same on both branches.
The first push still failed the Windows job on GitHub: `day_bounds` in `agenda.rs` had become unused. `ci-local.mjs` shows only
the end of that list, so the comparison here had missed it. The function is removed.

The second push ran the Windows tests: 4,482 passed and 1 failed, and it was right. "Open windows settings", "open display
settings" and "open taskbar settings" opened the settings of NEXUS instead of those of Windows. The pages of the Windows
settings are recognised on Windows only, and the wordings test leaves them out on Linux, so nothing here had shown it. The
page now wins, and a new test that runs on every system tries every page of the table in seven wordings.

The full test run found two mistakes of this work that the sentence set had missed: "play bohemian rhapsody on spotify"
searched for "play bohemian rhapsody" and forgot Spotify, and "check the latest branch of servx" listed all branches. Both
are repaired. After that every value (not only the feature) of the readable sentences the base had right was compared with the
base; no other loss was found.
