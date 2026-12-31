# 286: The speech engine on the laptop runs on one thread (2026-12-27)

Step 1 of [plan 269](../features/269-simple-commands-under-one-second-plan.md). The owner: "power off the laptop" took 7 seconds.

## What was wrong

While Groq refuses the key, and in privacy mode, the laptop's own engine (Moonshine) turns speech into text. It started one
thread for each of the 16 processor cores. A short command is too little work to share: the threads mostly waited for each
other, kept 15 cores busy, and a command took 2 to 5 seconds to be heard. Working out the command took 3 to 89 ms.

## What changed

- `lazy_stt.rs::stt_child_env` starts the engine with `MOONSHINE_ORT_SINGLE_THREAD=1`, a switch the engine already had.
- Both copies of `stt_server.py` set it as well, for a server that is started by hand.
- The test `the_local_engine_runs_on_one_thread` fails when any of the three is missing.

## Measured outside the app (the owner's laptop, on battery)

| | 16 threads | 1 thread |
|---|---:|---:|
| The owner's 6 short commands, median | 1,964 ms | 425 ms |
| The owner's 12 clips under 3.5 s, median | 3,360 ms | 677 ms |
| The owner's 18 longer sentences, median | 4,259 ms | 1,495 ms |
| One recording of 24 s | 15,913 ms | 8,452 ms |
| Two commands at the same moment | 1,673 and 3,108 ms | 481 and 811 ms |
| Processor cores in use | 15 | 1 |
| Memory (private) | 421 MB | 395 MB |

The words were the same in all 30 recordings of the owner and in the 24 s recording.

## A second delay, found in the live test

NEXUS keeps its connection to the engine for 90 seconds, but the engine closed it after 5 quiet seconds. So the first
"are you ready?" of nearly every command failed, and NEXUS slept 300 ms before it asked again (11 of 12 commands in the
test copy, and all commands in the owner's log). The server now keeps the connection for 120 s (`timeout_keep_alive`).
Checked with one connection left alone for 8 seconds: closed before, answers now.

## Live, in the isolated copy of the full app (debug build, on battery)

Recorded computer-voice commands, played into the microphone path. Shutting down was switched off in that copy.

| | One thread only | With the connection fix |
|---|---:|---:|
| Commands understood and answered | 12 of 12 | 8 of 8 |
| Turning speech into text, median | 1,078 ms (7 timed) | 795 ms (5 timed) |
| "Shut down the laptop", turning into text | 1,036 ms | 846 ms |
| Commands with the 300 ms sleep | 11 | 0 |

For comparison, the owner's log of 2026-12-26: 965, 2,102, 3,255 and 5,065 ms, and up to 7.1 s until the reply.
Some turns had no `[LAT]` line, so their total is not known; the engine's own time was 0.64 to 1.17 s in all of them.

## Not tested

- The owner's real voice in the running app, and the wake word check, which uses the same engine.
- On mains power, and other processors.
- This makes hearing faster, not better: the words are the same as before.
