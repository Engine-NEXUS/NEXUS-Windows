# 314: Silence is not a broken microphone

Date: 2026-12-30. Branch `integrate/307-308`. In the test build only, not in the daily copy.

## What was wrong

NEXUS restarted the microphone about once a minute: 294 restarts in the log of three days (275 in an earlier, shorter
count). It took digital silence for a stuck driver. It is not. On this laptop Windows runs a noise and echo filter
(`NoiseSuppression`, `AcousticEchoCancellation`) on the normal microphone path, and that filter gives zeros while nobody
speaks near the laptop.

| Measured on the owner's laptop | |
|---|---|
| Same second, normal path / without the filter | 0.000001 / 0.0009 to 0.03 |
| Sound came back in the log | 103 times, 78 of them without a restart in the 4 s before |
| Restarts followed by sound within 4 s | 25 of 294 |

The waiting time was wrong too: the code counted 33 callbacks a second, about 100 arrive, so "60 s" was about 20 s. Every
12th restart tried to stop and start the Windows audio service, which would cut the sound of every program.

## What changed

- `mic_probe.rs` (new): after a real 60 s of zeros NEXUS listens for half a second WITHOUT the filter. Only the loudness
  is measured, nothing is kept.
  - room heard: no restart; looked at again after 10 minutes, one precautionary restart per 30 minutes of zeros
  - zeros there too: restart, with gaps of 1, 2, 4, 8, then 15 minutes, and the owner is told once
  - muted in Windows: no restart, the owner is told once
  - no such path: restart with the same growing gaps, nothing is claimed
- `wakeword_oww.rs`: the zeros are timed by the clock; the restart of the Windows audio service is gone; the wrong
  "Intel SST driver may need a restart" warning every 10 s is gone.
- Stream errors, a missing device, stopped callbacks and the early restarts after a start work as before.

## Tested

- Six unit tests of the decision, and the real microphone: five of five looks heard the room (0.0008 to 0.0009),
  about 0.6 s each, while the daily copy was using the microphone.
- Full library tests: see the end of this note.

## Not tested

- The running app, in the test copy or the daily copy; a muted and a really dead microphone; the spoken message.
- **Whether the filter also swallows the owner's voice.** Sounds played by the laptop cannot answer it: the echo filter
  removes them on purpose. It needs about 20 calls of "Nexus" and 20 commands, recorded both ways at once on the laptop
  and scored. Until then it is only a possible reason for missed calls. The unfiltered path is mostly low rumble (98 % of
  its energy under 300 Hz), so switching to it would need a rumble filter and new loudness limits.

Library tests on the final code: 4,701 passed, 0 failed (1,049 + 3,652). The other local checks (`ci-local.mjs`) and the
Linux and macOS compile were not run for this change.
