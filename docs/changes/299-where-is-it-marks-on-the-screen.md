# 299: "Where is the save button?" gets a mark on the screen

Status 2026-12-28: built, tested, run live in the separate test copy. Not in the daily copy, nothing committed.

Plan [271](../features/271-every-area-to-four-stars-plan.md), step 4. Before, NEXUS could draw only inside a screen tour; "where is ..." needed Ghost mode.

## What it does now

- "Where is the save button?", "show me where I print", "where do I sign in", "where does it say total": NEXUS puts a ring around it and says where it is.
- "Circle", "underline", "highlight" and "draw an arrow to" work the same way, also for two things at once ("circle save and print").
- Several of the same name are all marked, up to 8: "I see 3 of them, sir."
- Greyed out, scrolled away, or in a window that is not in front: it says so and does not guess.
- "Clear the marks" takes them away. They also go after 7 s (20 s for drawings), when the window moves or changes, and with the next command.
- It never clicks, and clicks go through the marks.

## How it finds things

1. The app's own controls (Windows UI Automation).
2. The text on the screen (Windows text recognition).
3. A picture model: the one on this computer if it runs, else the cloud one if a key is there. That answer is only a guess, and NEXUS says "I'm not certain".

Steps 1 and 2 leave nothing on the internet and need no AI.

## Copied

The wordings, the matching and the order of looking are translated from Opensky (MIT, Saad Kamal and Opensky contributors; row in
[THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md)). Added here: other wordings, other names of a button, the taskbar, several marks, and marks that go
away with the window.

Files: `screen_point.rs`, `frontend/src/stage/ScreenMarks.tsx`.

## Tested live

32 questions in a test form, Calculator, Character Map, a web page in Edge and Paint; where the mark was drawn was compared with where Windows says
the control is.

| | First run | After the fixes |
|---|---:|---:|
| Right | 24 of 32 | **30 of 32** |
| Time to find it, middle | 391 ms | 93 ms |
| Slowest | 2.3 s | 1.5 s (text on a web page) |

- Fixed after the first run: greyed-out buttons, things scrolled out of view, text over two lines, "start" on the taskbar, and a wait of up to 9 s when the
  local picture model was not running.
- The two misses of the second run were spelling: Paint says "Colours" and the page "Add to favourites", the question said "colors" and
  "favorites". British and American spelling now count as the same. **That fix is covered by a test, but was not run live again.**
- The checking script called one more answer in each run wrong; both were right (the text box instead of its label; two drawings that are meant to stay together).

## Not tested

- The picture model in step 3: the test copy has no key.
- The second monitor: NEXUS says it can only draw on the main one.
- The owner's voice: the questions were given as text.
