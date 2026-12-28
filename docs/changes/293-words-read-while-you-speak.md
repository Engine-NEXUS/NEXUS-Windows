# 293: The words are read while you speak

Status 2026-12-27: built and measured in the separate test copy; in the daily copy since 23:45 the same day (build `bb91d8c113d03bdf`). Nothing committed.

## What was wrong

Since change 292 the reading started in the first pause, but it still had to read the whole command then: 0.3 to 0.8 s.

## What changed

- `early_words.rs` hands the local speech engine a piece every 0.4 s while you speak. The engine keeps what it has worked out, so in
  the pause it only has the rest to do. If it is still busy, the next piece waits and gets larger.
- `stt_server.py` has a new address for this, `/listen` (this laptop only). If a piece is lost or the engine restarts, it says so and
  NEXUS reads the whole recording as before.
- Half a second of silence is added at the end. Without it 2 of 12 commands lost or changed their last word.
- As before: only the engine on this laptop, commands up to 6 s, not while typing by voice and not in Ghost mode. If you go on after a
  pause, the engine starts again from the first word. `NEXUS_NO_EARLY_WORDS=1` turns it off.
- The live captions' own stream (`/stream`) was not used: it reads on its own clock and holds words back.

## Measured

36 recordings of 18 commands, two computer voices. The same words as reading the whole recording in 36 of 36.

| From the end of speech to the words | Change 292 | Now |
|---|---:|---:|
| Middle value (engine alone, calculated clock) | 540 ms | 403 ms |
| Slowest | 941 ms | 514 ms |

Live in the test copy, computer voice (a debug build, so the laptop was busier than usual):

| Command | Before 292 | 292 | Now |
|---|---:|---:|---|
| Close it | 0.92 s | 0.65, 0.71 s | 0.58, 0.60, 0.65 s |
| What is the volume? | 1.19 s | 0.98, 0.99 s | 0.77, 0.79 s |
| How much battery do I have left? | 1.52 s | 1.32 s | 1.10, 1.16, 1.34 s |
| Put this window in the top right corner | 1.64 s | 1.41 s | 0.71, 0.73 s |

The first 0.4 s of each is the pause that tells NEXUS you are finished. The engine works about 0.2 s longer per command in total.

## Not tested

- The owner's own voice, a speaker who pauses in the middle, a loud room, commands longer than about 3 s.
- With a working cloud key nothing changes: then the cloud reads the command.
