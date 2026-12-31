# 292: The words are read during the pause

Status 2026-12-27: built and measured in the separate test copy; in the daily copy since the same evening. Nothing committed.

## What was wrong

After the last word NEXUS waited 0.4 s to be sure you were finished and only then began to read what you said.

## What changed

- New `early_words.rs`, translated from Opensky (`f52d97f`, MIT: `speech.js`, `complete.js`): the reading starts after 0.16 s of silence.
  If you go on speaking it is thrown away. At most two readings per command, for commands up to 6 s.
- A whole built-in command ends the turn after 0.4 s even when NEXUS had started to wait longer for a slow speaker.
- Only the engine on this laptop does this: no cloud request, no change in privacy mode. Not while typing by voice, not in Ghost mode.
- `NEXUS_NO_EARLY_WORDS=1` turns it off, for measuring.

## Measured

End of speech until the words are known, same recordings, computer voice, one run each (two with early reading for the last two):

| Command | Before | After |
|---|---:|---:|
| Close it | 0.92 s | 0.65 and 0.71 s |
| What is the volume? | 1.19 s | 0.98 and 0.99 s |
| How much battery do I have left? | 1.52 s | 1.32 s |
| Put this window in the top right corner | 1.64 s | 1.41 s |

About 0.2 s faster each time. The early reading gave the same words as the full one in 36 of 36 recordings (two computer voices).

## Not tested

- The owner's own voice; a speaker who pauses in the middle; a loud room.
- With a working cloud key nothing changes: then the cloud reads the command, not this laptop.
