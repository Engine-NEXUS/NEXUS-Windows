# 269: Simple commands in under one second (plan, 2026-12-27)

**Status:** step 1 is built ([change 286](../changes/286-the-speech-engine-runs-on-one-thread.md)); the rest is a plan. Measured on the owner's laptop, on battery, with the daily copy running.

**Goal:** "Turn off the laptop", "close Chrome", "volume 30" are carried out **within 1 second** after the owner stops
talking, without the internet, without a daily limit, and with no more memory than today.

## The cause

Of a slow command, 60 to 70 percent is turning speech into text. Working out the command takes 3 to 89 ms.

Since 2026-12-26 Groq refuses the owner's key, so every command uses the speech engine on the laptop. That engine starts
threads on **all 16 processor cores** for a job that is too small to share. The cores wait for each other.

| Same engine, same recordings | 16 threads (today) | 1 thread |
|---|---:|---:|
| The owner's 6 short commands, median | 1,964 ms | **425 ms** |
| The owner's 12 clips under 3.5 s, median | 3,360 ms | **677 ms** |
| The owner's 18 longer sentences, median | 4,259 ms | **1,495 ms** |
| 80 computer-voice commands through the real speech server, median | about 2,100 ms | **485 ms** |
| Processor cores in use | 15 | 1 |
| Memory (private) | 421 MB | 395 MB |
| Words | | the same in 30 of 30 owner recordings |

The switch is an environment variable that the engine already has: `MOONSHINE_ORT_SINGLE_THREAD=1`.

This probably also explains part of the missed wake calls: 26 wake checks in the log ran out of time waiting for this engine.

## Why a new Groq key is not enough

- Groq's [free plan](https://console.groq.com/docs/rate-limits) allows **100 requests a day** per speech model (page read
  2026-12-27; NEXUS's own log says `Limit 100` too). After that every command is slow again.
- Hearing through Groq took 676 ms at the median in 18 logged turns (337 to 2,295). One thread on the laptop is as fast.
- Groq is still **better at the words**: 5.5 percent wrong on the owner's voice, against 28.7 percent for the laptop engine
  (`docs/testing/dictation/stt-owner-bench-2026-12-04.md`). So it stays as the second opinion.
- The paid Developer plan allows 200,000 requests a day.

## How others do it

| Who | What they do | For NEXUS |
|---|---|---|
| [Alexa](https://www.amazon.science/blog/on-device-speech-processing-makes-alexa-faster-lower-bandwidth) | speech is handled on the device; a second, earlier "have they finished?" check fires about 200 ms sooner and work starts on it | steps 1 and 2 |
| [Alexa research](https://arxiv.org/pdf/2305.13794) | prepares the answer from the early text, uses it only if the final text is the same | step 2 |
| [Deepgram Flux](https://developers.deepgram.com/docs/flux/voice-agent-eager-eot) | "eager end of turn": start early, throw the work away if the person goes on talking | step 2 |
| [Home Assistant Speech-to-Phrase](https://www.home-assistant.io/blog/2025/02/13/voice-chapter-9-speech-to-phrase) | listens only for sentences it knows: 150 ms on a Raspberry Pi 5, where the open-ended Whisper needs about 8 s on a Pi 4 | step 6, tested below |
| bungeejump | no AI for simple commands, everything warm before the call | NEXUS does the first; step 5 is the second |

**Tested: a recogniser that knows only NEXUS's commands.** Windows has one built in. With 1,248 command sentences it
answered in **6 ms** and added 37 MB. It got 72 of 80 computer-voice clips exactly right, but only **3 of the owner's 6**
commands, and took 2 of 24 other sentences for a command. The idea is right, this recogniser is not good enough for
the owner's voice. It is not part of the plan.

## Steps

Each step is one change with its own switch, tested in the isolated copy before the daily copy is rebuilt.

### Step 1: one thread

- Set the variable where the engine is started (`lazy_stt.rs::stt_child_env`) and as the default in both copies of
  `stt_server.py`. A test fails when it is missing.
- **Expected:** hearing drops from 1 to 5 s to about 0.4 to 0.8 s. The 7.1 s command would take about 2.7 s.
- **Pass:** median under 600 ms for the 80 clips through NEXUS itself, the same words, no wake check out of time in 20 tries.
- **Risk:** very long dictation. The 18 longer sentences were faster too; clips over 10 s are still to be measured.

### Step 2: start hearing before the silence is over

- Today NEXUS waits 320 to 400 ms of silence and only then starts. Start after 160 ms. If the owner goes on talking,
  throw that text away and start again. On the laptop this costs no request and no money.
- **Expected:** 160 to 240 ms less on every command.
- **Pass:** no sentence is cut off that is not cut off today; the thrown-away work stays under one core.

### Step 3: the laptop first, the cloud only when needed

| What the laptop heard | What happens |
|---|---|
| exactly a command NEXUS knows, and harmless | carried out at once, no cloud |
| a risky command (shut down, send, delete) | asks for confirmation at once, as today |
| no command, or a doubtful one | Groq hears the same recording; NEXUS uses the better text |

- This also makes the 100 free Groq requests last much longer.
- Privacy mode stays as it is: nothing goes to the cloud.
- Check first: in a small test the engine got 5 of the owner's 6 commands right when each recording ended with a short,
  clean silence, and 2 or 3 without it. Find the best ending on more recordings.
- **Pass:** on 100 commands spoken by the owner, no wrong action, and fewer mistakes than today.

### Step 4: forgive one wrong word

- "Shift down the laptop" and "power of the laptop" mean one thing. First compare by sound with the commands NEXUS knows
  (no AI, a few ms). The match must be clearly better than the second-best.
- Only when that fails, a small AI (Groq or Claude Haiku 5.5) picks **one command from the list or "none"**. It can never
  invent an action. This is the only place that adds time, and only for sentences that fail completely today.
- **Pass:** at least 8 of 10 misheard commands from the log reach the right feature; 0 of the 70 "talk only" sentences do.

### Step 5: ready before the call, and act before speaking

- The engine is stopped after 60 s without use and needs about 2.7 s to start. Keep it running while the laptop is in use, and
  stop it after 10 minutes without a call. **Cost: about 400 MB during use**, the same as today while Groq refuses.
- Carry out a harmless command first and speak afterwards. Fixed replies ("Shall I shut down the laptop?") come from the
  saved sound files. In the log, starting to speak took 65 to 1,598 ms.
- **Pass:** the first command after a break is as fast as the others.

### Step 6: a smaller and more accurate engine (trial, needs a download)

Same test for each: the owner's recordings, speed, memory. Only a clear winner replaces the engine of today.

| Candidate | Size | Why |
|---|---|---|
| [Streaming Zipformer, Indian English](https://huggingface.co/Akshatkasera007/STT-streaming-zipformer-indian-en) | 71 MB, Apache-2.0 | made for the accent, works while you speak, can be limited to known sentences; its own card reports 28 percent wrong words in this form, so open-ended it is no better |
| Smaller Moonshine model | about 120 MB | same program, less memory |
| Parakeet 0.6B | 791 MB in use | 375 ms and 11 percent wrong on the owner's voice, but too much memory |
| Today's engine on the Intel AI chip | not known | would free the processor; more work |

## What to expect

| | Today | After step 1 | After steps 1 to 3 and 5 |
|---|---:|---:|---:|
| Waiting for the end of speech | 320 to 400 ms | same | 320 ms |
| Turning speech into text | 965 to 5,065 ms | 425 to 677 ms | 270 to 520 ms after that wait |
| Working out the command | 3 to 89 ms | same | same |
| **Until it is carried out** | **1.3 to 5.5 s** | **about 0.8 to 1.2 s** | **about 0.6 to 0.9 s** |

The hearing times are measured (medians). The totals are sums, **not a live run**; other work on the laptop makes them longer.
Questions that need an AI answer take 0.5 to 1 s more.

## How it is proven

40 fixed commands, spoken by the owner twice, before and after each step, read from the `[LAT]` line: median, slowest, and
how many did the right thing. No step counts as done on automated tests alone.

## Order

Step 1 first and alone: it is a few lines and gives the most. Then 2, 3, 5, then 4. Step 6 only if 3 and 4 are not accurate enough.

## Decisions for the owner

1. **Now:** may step 1 be built, tested in the copy, and then put into the daily NEXUS (it needs a restart)?
2. **Before step 5:** are 400 MB during use acceptable for the fastest first command?
3. **Before step 6:** may the test models be downloaded (71 to 120 MB each)?
4. **Any time:** a new Groq key helps with the words. Free is 100 a day.

## Not known

- Why the 7.1 s command took 5 s for a short sentence: other checks were probably waiting for the same engine.
- The speed while plugged in; all numbers here are on battery.
- How well the engine hears the owner in a normal day: only six short commands were recorded.
