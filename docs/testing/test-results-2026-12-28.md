# Test results of changes 285 to 303 (2026-12-28)

Short version. Each change has its own note in [docs/changes](../changes/). The long papers, one per topic, are in the NEXUS-PAPERS repository under
`research/nexus-december-2026/`.

## Automatic tests, final run

| Suite | Passed | Failed | Not run |
|---|---:|---:|---:|
| Rust, whole library | 4,558 | 0 | 99 |
| Rust, integration programs | 21 | 0 | 7 |
| Screen | 1,469 | 0 | |
| Desktop control on its own | 166 | 0 | |
| Agent watch on its own | 133 | 0 | |
| Contributor setup | 50 | 0 | |
| Python | 59 | 0 | 12 files |

Desktop control and agent watch repeat parts of the library, so the rows cannot be added up. Local project checks: 38 of 45. The other seven need packages
that are missing on this laptop. Broken on purpose: 17 of 17 breaks in the contributor setup and 8 of 8 in agent watch were noticed.

## Per change: data and result

| Change | Tested with | Result |
|---|---|---|
| [285](../changes/285-the-same-request-in-other-words.md) other wordings | 954 sentences, 2 blind sets (187 and 131), 119 heard in a room, 33 live turns | 57 % to 92 % on the first try |
| [286](../changes/286-the-speech-engine-runs-on-one-thread.md) speech engine | 31 real recordings, 20 live commands | 1,964 to 425 ms, same words |
| [287](../changes/287-both-wake-gates.md) wake word | 45 calls and 130 other words at 3 loudness levels, 22 live | check reads 27 of 29 (before 1); live 9 of 10, 0 false |
| [288](../changes/288-one-answer-to-a-silent-call.md) silent call | 80 recordings, 16 live commands | 17.5 to 4.0 s; 79 of 80 |
| [289](../changes/289-the-orb-is-seen-leaving.md) orb leaves | 11 live closes, 8 calls | seen moving for 0.2 s (before 0); 8 of 8 |
| [290](../changes/290-close-undo-and-do-it-again.md) close, undo, again | 14 live, repeated the next day | all right |
| [291](../changes/291-show-numbers.md) show numbers | one window with 116 controls | read in 0.1 to 0.2 s |
| [292](../changes/292-words-read-during-the-pause.md), [293](../changes/293-words-read-while-you-speak.md) reading early | 36 recordings, 4 live commands | 540 to 403 ms, same words 36 of 36 |
| [294](../changes/294-steps-that-worked-are-remembered.md) remembered steps | live on the hidden desktop | second time without a model |
| [295](../changes/295-one-place-decides-what-needs-a-yes.md) asking first | 40 requests, 595 button names, 26 real button checks | 18 unasked before, now 0; 26 of 26 |
| [296](../changes/296-project-names-of-several-words.md) names of several words | 37 sentences, live | right |
| [297](../changes/297-a-new-request-is-not-a-yes-or-no.md) yes or no | 86 sentences, 1,209 from the feature list | 86 of 86; 2 still asked again |
| [298](../changes/298-project-names-for-everyone.md) project names | 77,780 names (28,078 Indian), 48,784 sentences, 144 sound clips | text about 98 to 99 %, sound 79 % |
| [299](../changes/299-where-is-it-marks-on-the-screen.md) where is it | 32 live questions in five programs | 30 of 32, 93 ms |
| [303](../changes/303-any-ai-service-can-do-the-thinking.md) any AI service | 8 real addresses, a stand-in service live | works; no paid service tried |

## The two old cloud tests of change 296

| | 100 projects | 300 projects |
|---|---:|---:|
| Sentences | 5,190 | 7,496 |
| Right with change 296 | 77.0 % | 73.1 % |
| Wrong project | 2.0 % | 1.6 % |
| Wrong after their repairs | 0.04 % (2) | 0.7 % (56) |

Everything they found is in change 298.

## The three cloud sessions of 28 December (300, 301, 302)

On their own branches, not merged. Linux, no microphone, no Windows, no real service.

| | Test data | Result | New automatic tests |
|---|---|---|---:|
| 300 everyday wordings | 9,918 sentences; 9,764 of them counted | 4,475 right before, 9,614 after (98.5 %); held-out commands 28.6 % to 95.6 %; new wordings on their first run about 80 % | 18 |
| | 2,271 sentences that only mention a command | risky actions 19 before, 0 after; 22 harmless ones still start | |
| 301 AI cost page | 324,000 made-up records in the comparisons, 110,000 for speed | every total equal to the separate calculations; 85 ms to read 110,000 | 42 |
| 302 larger tasks | 2,000,000 simulated tasks, and 10,000 more | 0 rules broken, 0 endless loops, 1 false "done"; 448,470 of 448,470 solvable tasks solved by a perfect model; 18 of 18 deliberate breaks noticed | 24 |

**All three together with the uncommitted work**, on this laptop, 29 December: 4,626 Rust tests and 1,485 screen tests passed, none failed; 100,000 more simulated tasks without a broken rule
or a false "done"; 42 of 46 new commands right (27 before) and 14 of 14 plain sentences ignored. The first run had 3 failures: 300 opened the settings of NEXUS for "open display settings", and a
Ghost test disturbed two others. Repaired; the repair of 300 is not on its branch yet. Details: [handover](../history/handover-2026-12-29.md), section 4.

## Not tested

- People's voices, apart from 31 recordings and ten calls of one speaker.
- False wake-ups per hour in a real room.
- Two late repairs in the running app (spelling of "colors", a wrong key refused with error 400): automatic tests only.
- An answer from a real paid AI service.
- A yes that changes something on GitHub.
- Real presses in a browser or Office, a second monitor, another laptop.
