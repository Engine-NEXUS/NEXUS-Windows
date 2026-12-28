# 270: A wake word that answers (plan, 2026-12-27)

**Status:** steps 2 and 3 are built and run in the isolated copy ([287](../changes/287-both-wake-gates.md), 2026-12-27) and are in the daily copy; the owner's calls are still to be counted. The rest is a plan. Builds on [252](252-on-device-wake-checker-plan.md) and
[264](264-stability-first-plan.md) step 4.

**The owner's report:** "Nexus" is missed 1 to 2 times out of 5, after training on 3,000 to 4,000 recordings.

**Goal:** at least 95 of 100 calls at the desk and 90 of 100 across the room, with at most 1 false wake in 8 hours. Then
98 of 100 at the desk. Counted live, not estimated.

**Rule from the owner:** training data stays on the server and in the private repository. It is not downloaded to the laptop.

## Why calls are missed

A call has to pass two gates: the wake model must notice it, and a second check must agree. Both lose calls.

### 1. The second check throws away most of what the model notices

Daily logs of 26 and 27 December, before change 286:

| | Calls |
|---|---:|
| Noticed by the wake model (score 0.68 or more) | 70 |
| NEXUS woke | **2** |
| Refused because the check was too slow (41) or its engine was not running (4) | 45 |
| Refused because the check wrote other words (14) or nothing (8) | 22 |
| No result in the log | 1 |

The log cannot say which of the 70 were the owner and which were room talk. But calls scoring 0.967 and 0.974 were refused
after the check ran out of its 2.5 s. The cause: Groq refuses the key (since 26 December), so the slow engine on the
laptop did the checking. Change 286 brought one check down to about 0.55 s. In the short time since then: 2 calls noticed, both
checked in time, both refused ("Hey," and nothing).

The on-device check of plan 252 could decide without any of this, but it has nothing to compare with: every log line says
`takes=0`. The ten setup recordings in the app were never made. The training recordings do not count for this.

### 2. A quiet voice is cut away before the model hears it

NEXUS drops every 80 ms piece of sound below a level of 0.003, and the soft parts of "Nexus" go with it. NEXUS also prepares
the sound differently (`wakeDspProfile: legacy`) from how the model was trained (`aligned`).

The shipped model, 45 computer-voice calls per box:

| Level of the voice | Now | As trained | As trained, filter at 0.0005 and gain up to 30 |
|---|---:|---:|---:|
| 0.022 | 45 | 45 | 45 |
| 0.013 | 39 | 44 | 44 |
| 0.007 | **10** | 21 | 43 |
| 0.003 | **0** | 1 | 40 |

It has a price. Of 130 clips with other words, this many would pass the first gate:

| Level | Now | As trained | Finer filter |
|---|---:|---:|---:|
| 0.3 (peak) | 11 | 13 | 14 |
| 0.06 (peak) | 6 | 12 | 17 |
| 0.015 (peak) | 0 | 0 | 16 |

So the finer filter needs a second check that works. Most calls NEXUS noticed in the logs arrived at 0.01 or louder; calls that
were too quiet leave no trace, so their number is unknown.

### 3. The recordings are mostly computer voices, and all real ones are one person

| What the wake model learned from (audit of 6 November) | Clips |
|---|---:|
| Computer voices | 4,000 |
| The owner's own recordings | 448 |
| Other real people | 0 |

A later training run used 652 from the owner's microphone and 8,485 computer voices. More copies of the same kind of sound do not
help. The best stored result for the shipped model on recordings kept out of training is 120 of 137 (88 %): **1 in 8 is missed
before the second check even starts.** On 34 hours of ordinary speech it also raises 44 false alarms an hour. That is why
the second check has to be so strict, and strict checks lose real calls.

### 4. The base under the model is the weak one

NEXUS uses openWakeWord. LiveKit tested five open-source engines on one hard test on 22 December 2026 (their own test, and
it may favour them):

| Engine | Calls caught at 0.5 false alarms an hour |
|---|---:|
| LiveKit WakeWord 2 | 89 % |
| LiveKit WakeWord 2, small chip version | 78 % |
| nanowakeword 3.0 | 49 % |
| openWakeWord 0.6 (the kind NEXUS uses) | 46 % |
| microWakeWord | 0 % |

It needs about 1,000 made-up clips, no recordings, 11 minutes on a rented GPU and about 1.60 dollars of speech, which fits
LiveKit's free credit. The model is 7 MB and Apache-2.0. Picovoice claims 97.3 % at 1 false alarm in 10 hours for its closed
engine. "Misses 1 to 2 of 100" is reached in quiet rooms or by such products, not by every open-source project.

### 5. The microphone sometimes gives silence

Ten times in the five logs kept on this laptop NEXUS wrote that every microphone gave pure silence at start, five of them on 27 December. While that
lasts no wake word can work. The model is not to blame for those.

## Steps

| # | Step | What it should fix | Who |
|---|---|---|---|
| 1 | **Count.** The owner says "Nexus" 20 times at the desk and 20 times across the room; `wake-live-count.mjs` counts. | A true number, and which gate loses the calls | owner, 10 minutes |
| 2 | **Repair the second check.** A check that times out is asked again instead of refused. Time-outs no longer block the room for others. The ten setup recordings switch on the on-device check, first only as a log line. | Reason 1 | build; owner records 10 times "Nexus" |
| 3 | **Let quiet voices through.** Prepare the sound as in training, with the finer filter. Only together with step 2. | Reason 2 | build |
| 4 | **Train "Nexus" with LiveKit WakeWord 2** on the server or in Colab, for "Nexus" and "Hey Nexus". Compare it with the current model on the same kept-out recordings, on the server. | Reasons 3 and 4 | owner makes the LiveKit account; build |
| 5 | **Run both side by side** in the isolated copy, then one day in the daily copy with the new one only writing to the log. Switch when it wins. | Proof before the change | build |
| 6 | **Only if step 5 falls short:** record 10 or more other people (30 calls each) and train again on the server. | Reason 3 | owner |
| 7 | **Silent microphone:** find out why all devices give silence at start, and recover without a restart. | Reason 5 | build |

Order: 1, then 2 and 3, count again, then 4 and 5. Step 7 can run beside them.

## When a step counts as done

- Steps 2 and 3: the same 40 calls again, better than step 1, and no more false wakes over one normal day.
- Step 4: more calls caught than the current model on the kept-out recordings, at no more than 0.5 false alarms an hour on
  the 34 hours of speech. If not, the current model stays.
- Step 5: 95 of 100 at the desk, 90 of 100 across the room.

## Risks

- **"Nexus" is short.** Picovoice advises at least six sounds; "Nexus" has exactly six, "Hey Nexus" eight. If "Nexus" alone stays
  below the goal, "Hey Nexus" is the safer call, and the owner decides.
- LiveKit's Rust library pins another version of the ONNX runtime than NEXUS. The model may have to be run directly.
- Training would send the words "Nexus" and "Hey Nexus" to LiveKit to be spoken, never the owner's recordings.
- The 7 MB model used 16.5 ms of processor time per second of sound in their test. To be measured here.

## Where the data is

Checked by name and size only. The private repository holds the owner's selected recordings in large-file storage; 3 of 3 sampled files
are really there. Its README says the computer voices and public noise sets are **not** in it, and that 397 older files
were already missing. Whether the server has them was not checked.

## What was not tested

- The owner's voice: all level tests used three Windows voices, with added hiss, not a real room.
- False alarms over hours with the finer filter.
- LiveKit WakeWord 2 with the word "Nexus". No model was downloaded.

## Sources

- [LiveKit WakeWord 2](https://livekit.com/blog/livekit-wakeword-2) and its [repository](https://github.com/livekit/livekit-wakeword)
- [Picovoice: choosing a wake word](https://picovoice.ai/docs/tips/choosing-a-wake-word/) and its [benchmark](https://picovoice.ai/docs/benchmark/wake-word/)
- [Apple: voice trigger, a small detector and a larger checker on the device](https://machinelearning.apple.com/research/voice-trigger)
- Earlier evidence: [audit of 6 November](../research/voice-accuracy/03-current-evidence-and-training-plan-2026-11-06.md)
