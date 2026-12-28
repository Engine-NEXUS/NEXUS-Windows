# 289: The orb is seen leaving

Status 2026-12-27: built and tried live in the separate test copy. Not in the daily copy, nothing committed.

## What was wrong

The owner closed the orb with the talk key and it "disappeared in thin air", captions too (daily log 18:52:41).

- The pouch did pull back to the screen edge, but the whole frame faded out over the same 300 ms. Measured: it was never seen
  moving while still solid (0 ms, three of three).
- The microphone caption and the answer caption were removed in one frame.

## What changed

- `stage/stageLeave.ts`: the pouch pulls back in 420 ms, slowly at first, and stays solid until the last 60 ms.
- `SpeechPill.tsx`, `ResponseCaption.tsx`: when the orb is closed the caption moves up and fades in 260 ms. An answer that takes
  the place of the microphone caption still replaces it at once.
- `webhook.rs`: a NEXUS asked to quit for an update waits until it is no longer listening, thinking or speaking (at most 20 s).
  Before, it only waited for a request in progress, so it could quit in the middle of listening.

## Tested

- 5 new screen tests; 1,457 pass.
- In a browser, three times each: seen moving while solid for 0 ms before, 208 to 234 ms after.
- Live in the test copy, 11 closes (9 while listening, 2 during an answer): seen moving for 216 to 250 ms, captions fade for 200 to 217 ms.
- The owner's way of testing, "call, close, call, close": 8 of 8 calls woke, 2.5 to 3.5 s after the last close.
- Asked to quit 0.8 s after a call, NEXUS first said its sentence and then quit (6.8 s).

## Does calling and closing teach NEXUS anything?

No. Closing clears the recording and nothing else. The counters that make the wake check stricter hold rejected sounds only, stay in
memory for at most 15 minutes and are not written to disk. The wake word model never changes on this laptop.

## Not tested

- The classic (box) orb style; the bottom position; how it looks to a person: the numbers come from the page itself.
