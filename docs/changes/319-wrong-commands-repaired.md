# 319: The wrong commands are repaired

Date: 2026-12-31. The owner: "Repair wrong commands". These are the faults that the comparison with Benson and opensky found (318), and their near relatives.

**Nothing here was run live.** No laptop was connected. No star goes up.

## What was wrong, and what happens now

| Said | Before | Now |
|---|---|---|
| "Press control s", "press enter", "hit escape", "press the left arrow key", "press tab three times" | **no key worked outside Ghost mode** ("I can't perform that action yet"), or a button of that name was searched | the key is pressed, as often as said |
| "Press alt tab" | a button "alt tab" | the other window, checked |
| "Start a new line" | nothing | Shift and Enter |
| "Type my name is Ravi then press enter" | typed "then press enter" too | types the words, then presses Enter, and only if the words went in |
| "Find the word invoice on this page" | a web search | opens the find box of the app and writes the word there |
| "Search the web for cheap flights" | searched for "the web for cheap flights" | "cheap flights" |
| "Make the text bold", "underline this" | nothing | bold, italic or underline for what is selected |
| "Open a fresh tab", "bring back the tab I just closed", "go to the address bar" | a button or an app of that name | does it |
| "Show numbers on everything I can click" | an app of that name | the numbers |
| "Click next to continue" | a button "next to continue" | the button "next" |
| "Turn on dark mode" | opened the settings | changes the theme of Windows, reads it back, and says so only then |
| "Undo that" | always the last file action, even one from this morning | the app's own undo, unless NEXUS changed a file in the last ten minutes |
| "Go to sleep" | an app called "sleep" | asks whether the laptop should sleep |
| "Tell me when the download is done" | watched a coding agent called "download" | says it cannot watch downloads yet |
| "Save that as a skill called morning setup" | stored it as a memory | saves the waiting routine, or says that none is waiting |
| "Forget that shortcut" | removed a memory | forgets the last remembered steps |
| "Move the screenshots, not the videos" | moved the screenshots **into** Videos | moves nothing and asks for one plain order |
| "Rename the folder to Holiday plans and move it to the desktop" | one very long name | the same |
| "Show me how to add a printer" | an app called "me how to add a printer" | a normal question |

"Open Spotify and then open Discord" was refused as a whole, because "open Spotify" was not allowed as one of several steps. It is now: the sentence becomes a plan of two steps.

## When a spoken key is not pressed

- Enter in a chat or mail window: it would send. "Send it" is the way, with its question.
- Enter or Space on a button that pays, deletes or sends.
- Delete, or Ctrl+D in Explorer, when the cursor is not in a text.
- Windows+L. Every key that changes something, in a password field or a terminal; Escape, Tab, arrows and F-keys may go there.
- All of this is checked again before every single press, and another window in front ends it.

## Tested

- The new code: `spoken_keys.rs`, and tests beside every changed part.
- The sentences went in as text. Three sets were written before the program saw them, by the same AI session that made the repair: **90 of 96, 41 of 47 and 50 of 51** right the
  first time. The misses of the first two sets were then repaired, and those sentences are now a fixture (`tests/fixtures/wordings/repaired.txt`).
- The one miss of the third set is older than this change and stays: "we find peace in this document" looks for a file called "peace".
- The 100 sentences of 318: 80 done, 17 passed on, 3 answered with a question or "I can't", none wrong. NEXUS was repaired with them in view, so this is no blind score.
- All Rust tests on Linux: 4,722 passed, 0 failed, 67 skipped. The 43 other local checks pass, with the clicking trials in them. Windows: GitHub's result of the last commit
  of this change.
- Two mistakes of this repair itself were found by older tests and put right: "address bar" and "tell me when kiro is done" had stopped working.

## Not tested

- Any of it in the running program or by voice. Pressing keys, the find box, the theme and reading what has the keyboard are Windows code. GitHub compiles it on Windows, but no
  test there presses a key in a real app. `laptop::tests::a_real_theme_is_changed_and_put_back` is a manual test for the theme.
- The find box is recognised by the keyboard moving to another field. An app that shows its box without that gets nothing typed, and NEXUS says so.
