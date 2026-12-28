# 290: Close it, undo that, do it again

Status 2026-12-27: built and tried live in the separate test copy; in the daily copy since the same evening. Nothing committed.

## What was wrong

"Close it", "close everything", "close the others", "open it again" looked for an app with that name. "Close all windows" asked about
shutting down. "Undo that" knew file actions only. "Do it again" went to the chat model.

## What changed

- New `window_actions.rs`, copied from bungeejump (`bec5979`, Apache-2.0): the phrases, the list of the last 8 requests, and how each
  is taken back. The licence text is in `licenses/Apache-2.0.txt`.
- "Close it" closes the window in front. "Close all Chrome windows" closes one app's. "Close everything" and "close the others" say how
  many and which, and wait for a yes; they close exactly those windows.
- "Put this in the top right corner", halves, quarters, thirds, full screen, also with an app name.
- "Undo that" takes back what NEXUS did in the last 5 minutes: closing, opening, moving, minimizing, a tab, the volume. "Open it again"
  works for 30 minutes. "Redo" and "do it again" say the earlier sentence once more, so it asks the same questions again.
- A file action keeps its own undo, and a plain "undo" in a text is still the app's own.
- What cannot be taken back (typing, a click, a message) is said, not pretended.
- A browser is opened again with its own "reopen closed window". Another app with several closed windows comes back with one, and
  NEXUS says so.

## Tested

- 6 new tests with bungeejump's sentences and with sentences that must keep their meaning. 1,582 tests of the changed parts pass.
- Live in the test copy with Character Map windows: close it, open it again, corner, undo, redo, do it again, close all windows + no,
  close the others + yes, undo, close all of one app. All 14 did the right thing. Voice starts 65 to 145 ms after the words are known,
  about 0.7 s when an app has to start.

## Not tested

- Opening a browser again: it needs keys, and the test copy's hidden desktop takes none.
- Undo of the volume, a tab and minimizing. A program that asks whether to save. A second screen.
