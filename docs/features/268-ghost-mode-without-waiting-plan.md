# 268: Ghost mode without the waiting (plan, 2026-12-27)

**Status:** a plan. Nothing in it is built.

**Source studied:** [yemcube/bungeejump](https://github.com/yemcube/bungeejump) at commit `bec5979` (Rust, Apache-2.0).
Its code and documents were read. It was **not** run, so its speeds below are its author's figures. Reused code needs a
row in `THIRD_PARTY_NOTICES.md`.

**Rated table:** [feature by feature, both projects](268b-nexus-and-bungeejump-compared.md).

**Goal:** a simple spoken command is done within **1 second** after you stop talking, and a request with several steps
starts moving within **2 seconds**. Today a turn takes 1.4 to 7.1 s.

## The short answer

1. **Pressing keys and moving windows is not what makes NEXUS slow.** In the turns measured, the action itself took
   4 ms. Turning your voice into text took 1.0 to 5.1 s.
2. **bungeejump is fast mainly because it recognises speech on an NVIDIA card.** This laptop has an Intel Arc B390 and no
   NVIDIA card, so that part cannot be copied as it is.
3. **Their control engine can be copied almost whole.** It closes 20 of the 28 gaps in the rated table.
4. **It is not free of delay either.** Its own documents give 3 to 17 s for tasks on websites, and about 1 task in 12
   that is done but reported as failed.

## What was measured on this laptop

Everything here was measured **on battery, at 16 to 18 %**. It is repeated on mains power in step 3.

| What | Result | How sure |
|---|---|---|
| Waiting until you have finished | 320 to 400 ms | daily copy's log, 4 turns |
| Speech to text, local engine | 965, 2,102, 3,255 and 5,065 ms | the same 4 turns |
| Understanding the sentence | 3 to 89 ms | the same log |
| Doing it | 4 ms | the same log |
| Starting to speak the answer | 65 to 1,598 ms | the same log |
| Whole turn | 1,400 to 7,088 ms | the same log |
| Local engine alone, sentences of 1 to 1.5 s | median 2.1 to 2.6 s, using about 12 processor cores | 4 to 8 test sentences per run |
| The same engine, streaming while you talk | median 2.8 s after the end, **no gain** | 8 sentences, same text 8 of 8 |
| Same engine at high priority | median 1.7 s | 6 sentences, one run |
| Reading the controls of a window, as Ghost does now | 25, 33 and 92 ms | 3 windows |
| The same in one bundled read | 22, 37 and 50 ms | the same 3 windows |
| Ghost clicks in daily use | **no data**: the timing file does not exist | checked |

What follows from it:

- The Groq key is rejected, so every command uses the slow local engine. With a working key, Groq took 314 ms on the
  owner's voice (measured earlier, plan 265).
- The wake check uses the same slow engine. In the log, 26 checks ran out of time and the wake was dropped. Many of
  them were probably other people talking, but a real "Nexus" can be lost this way too.
- Bundled reading helps on large windows only. It is worth doing, but it is not the big win I expected.

## How bungeejump does it

| Part | How it works | In NEXUS today |
|---|---|---|
| Speech | Whisper large-v3-turbo on an NVIDIA card, always loaded; 0.1 to 0.3 s claimed | Local engine on the processor, 1 to 5 s |
| End of sentence | 400 ms of silence, or at once when the talk key is released | Same: 320 to 400 ms, or when the key is released (`hotkey.rs`) |
| Names on the screen | Given to the speech engine as a hint; 35 → 52 of 66 names right (claimed) | None for commands |
| Simple commands | About 1,000 lines of rules, no model; 9 ms claimed | Many rules, but with gaps (below) |
| "Click Save" | Exactly one control with that name: press it | Same idea, plus text recognition and vision as fallback |
| Several steps | Splits only where the next part starts with an action word | Splits, but refuses the whole sentence if one part is unknown |
| Larger requests | One model call writes a list of steps; each runs as it arrives and is checked | Built (`ghost_planner.rs`), **off**, never run live |
| Waiting | Looks every 5 ms at first, then every 25 ms, until the result is there | Every 50 ms, plus fixed pauses of 200 to 1,000 ms in browser and app-opening code |
| Undo | Keeps the last 8 requests and how to reverse each | Files only |
| Memory | Repeats a list of steps that worked before, checks it, forgets it if it fails | None for screen tasks |
| Tests | Small fake apps, and a guard that only lets tests touch those apps | Rules are well tested; the live path is hardly tested |

**Where NEXUS is ahead, and must stay ahead:** confirmation before sending or deleting, checking the target window again
before a click, the vision fallback, spoken answers, coding agents, and working without "Nexus" in Ghost mode.

## What NEXUS does not understand yet

I put 100 commands of the kind bungeejump handles through NEXUS's normal command rules. **About 40 went to the wrong
place or nowhere.** This tested the first set of rules only: later steps, or an active Ghost session, may still catch
some.

| Kind | Examples | What happens now |
|---|---|---|
| Closing by pointing | "close it", "close the top one", "close all Chrome windows" | Looks for an app called "it" |
| Closing several | "close everything", "close everything except this" | Looks for an app called "everything" |
| | "close all windows" | **Asks about shutting down the laptop** |
| Placing windows | "put Chrome in the top right corner", "move it to the other monitor" | Not understood |
| Tabs by name | "go to the Zoho tab" | Tries to open an app called "zoho tab" |
| Going back in time | "do it again", "reopen it", "undo the last two things" | Goes to chat |
| | "undo that", "bring it back" | Undoes the last **file** action, whatever you did last |
| Correcting | "no, the other one", "that's wrong" | Goes to chat |
| Acting inside an app | "write hello in Notepad", "choose Arial in the font box" | Goes to chat |

## The plan: copy first, build only what is left

**Changed 2026-12-27 at the owner's request.** The first version rebuilt their features one by one. This one copies their
engine whole and connects it.

### Why this can work

- **The licence allows it.** Apache-2.0: we keep their licence text, name the source and mark what we changed.
- **The engine is separate from their app.** Four parts (`bj-platform`, `bj-world`, `bj-brain`, `bj-exec`) do all the
  laptop control. They use nothing from their windows or voice code. Without the Mac file that is about 12,600 lines.
- **There is one door in:** `run_command(request, planner, confirm, options)`. It reports each step, asks before risky
  ones, and accepts corrections while it runs.

Of the 28 features where we are behind, this brings:

| How | Features |
|---|---:|
| With the engine | 20 |
| With the engine, plus a small page of our own (AI use and cost) | 1 |
| With their speech code, if it is fast enough here | 4 |
| Not by copying: wake word, side talk, setup and download | 3 |

### How it is connected

```
your voice → NEXUS (hears, understands, decides who does it)
                 ├─ NEXUS's own features: files, mail, agents, music, reminders …
                 └─ nexus-hands.exe (their engine) → windows, tabs, clicks, larger tasks
             NEXUS speaks the result, asks the questions, and can stop it at any time
```

**A separate small program, not mixed into NEXUS.** Reasons:

- Their README asks for Rust 1.100 or newer; NEXUS is fixed to 1.93.1. Version 1.100.1 is already on this laptop.
- They use newer versions of the same Windows libraries.
- NEXUS ends completely on an internal error (`panic = "abort"`). A fault in copied code must not take NEXUS down.

### What we take and what we keep

| Area | Use | Reason |
|---|---|---|
| Closing, placing windows, tabs, undo, "do it again" | theirs | ours is missing or weak |
| Clicking by name, several steps, larger tasks, corrections, remembering steps | theirs | ours is off or little tried |
| Files, mail, calendar, agents, GitHub, maps, music, memory about you | **ours** | ours is better |
| Dictation ("type what I say") | **ours** | ours is better |
| Speaking, orb, settings, wake word | **ours** | theirs would be a second assistant |
| Clicking where no names can be read | theirs first, ours as fallback | ours cross-checks text and picture |
| Their app window, pill, character, voice output, Mac code | not copied | not needed |

**One command has one owner.** NEXUS checks its own features first. "Undo that" goes to whichever side acted last.

### What must be changed in their code

Small edits, each listed in `engine/UPSTREAM.md`, so that later versions of theirs can be taken over:

1. **Input mark:** their key presses carry a different mark than ours. Without this change NEXUS would think you are typing.
2. **Data folder:** NEXUS's own folder, separate for the daily and the test copy.
3. **Keys:** come from NEXUS for each start. Their own key storage and `.env` file are not used.
4. **Questions:** "Should I press Send?" is asked by NEXUS, by voice. No answer means no.
5. **Forbidden windows:** never NEXUS itself, banks, password managers or terminals. NEXUS's list applies on top of theirs.
6. **Logs:** no typed text and no screen text in log files.
7. **Off at first:** camera, web lookup, drawing.

### Steps

Each step is one pull request and is tested in the separate copy. Nothing changes for daily use until step 3.

| Step | What | Done when |
|---|---|---|
| **1. Copy** | The four parts into `engine/`, with licence, source commit and a row in `THIRD_PARTY_NOTICES.md`. Read the code for anything unsafe. Their unit tests run in our CI. | It builds here, and their tests pass |
| **2. Connect** | `nexus-hands.exe` (new, small) and `hands.rs` in NEXUS: send a request, show steps, ask, correct, stop. Switch **off** by default. | Their live tests for closing, undo, series and stopping pass through our connection, on test windows only |
| **3. Simple commands on** | Closing, windows, tabs, undo, exact clicks. No AI model needed. | 95 of our 100 test sentences right; ordinary talk triggers nothing; 0 wrong windows closed in 50 tries; the time per action is measured |
| **4. Larger tasks on** | Their planner, corrections halfway and remembered steps | 18 of 20 test tasks right, none wrongly reported as done, none sent or deleted without asking |
| **5. Speech** | Their Whisper code with the second listen, hints from screen names and noise filter. NEXUS keeps the microphone. Trial on the Intel graphics. | Median 400 ms or less on battery, and no more mistakes than today |
| **6. Clean up** | Remove our replaced code (`ghost_planner.rs`, `ghost_lines.rs` and others) | Two weeks of daily use without going back |
| **7. Extras** | One at a time: drawing, camera questions, guide mode, cost page | Each tried live |

Step 5 does not depend on steps 1 to 4 and can run at any time.

### Where our own work is still needed

- The connection (steps 1 and 2) and the rule for who does what (step 3).
- Wake word: [plan 252](252-on-device-wake-checker-plan.md). Side talk and the installer: not planned yet.
- The fixed pauses in our own `browser.rs` and `launcher.rs` disappear only where their engine takes over.

## Risks

- **It may not build at once.** I tried it without downloading anything; two of their libraries are not on this laptop
  (`resvg` and a newer `hyper-rustls`). So the build is **not proven**. Step 1 settles it before anything else is done.
- **The project is about 10 days old** and changes daily. We take one fixed commit, not every new version.
- **It is not free of faults.** By its own account about 1 task in 12 is done but reported as failed.
- **Two programs that press keys.** Only one may act at a time; NEXUS holds the lock.
- **Its planner was tuned for Claude Haiku.** Groq or Gemini are supported, but may do worse. That is measured in step 4.
- **Speech stays slow until step 5 works or the Groq key is replaced.** Copying the engine makes NEXUS do more, but does
  not shorten the 1 to 5 s of listening.

## Owner decisions

1. **Before step 1:** may the libraries the engine needs be downloaded? All 530 entries in its list come from the official Rust
   library site.
2. **Before step 4:** which model plans larger tasks? **Recommended: Claude Haiku 5.5**, which their planner was made for, with
   Groq or Gemini as fallback. The names of visible controls are sent to it.
   - Estimate: about $0.001 per request, so 1 to 2 cents at most for one long task. Screenshots cost extra.
   - It needs its own API key. Usage is separate from a Claude plan; Max, Ultra and Team plans include
     [monthly API credits](https://support.claude.com/en/articles/17154008) that can be claimed for it.
   - The key goes into NEXUS's key storage, **never** into a Windows environment variable: Claude Code would use it too.
   - NEXUS gets a daily spending limit in step 4, on top of the monthly limit in the Claude Console.
   - It stays the default only if it beats Groq and Gemini on the 20 test tasks, in success and speed.
3. **Before step 5:** may the speech model (547 MB) and the build tools for it be downloaded?
4. **Any time:** a new Groq key (Command Hub, API Keys). It is the quickest way to faster hearing.

## Not known yet

- Whether the engine builds and runs on this laptop.
- How much memory it uses next to NEXUS.
- Whether the Intel graphics chip is fast enough for speech.
- How the measurements above look on mains power.
