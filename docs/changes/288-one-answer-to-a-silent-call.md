# 288: A call without a command gets one answer, after 4 seconds

Status 2026-12-27: built and tried live in the separate test copy. Not in the daily copy, nothing committed.

## What was wrong

"Nexus", then silence: the orb disappeared, came back, and only then said "I didn't hear you, sir", 17.5 s after the call
(owner's log 2026-12-27, three times). Four things added up:

1. The end of the word "Nexus" is in the recording. One or two pieces of 80 ms counted as the start of a command. Such a
   recording could end neither as "silence" nor as "nobody spoke", so it ran for its full 10 s.
2. The screen gave up on its own after 8 s and hid the orb.
3. The empty recording then opened a second one of 8 s, and the orb came back.
4. The answer came only after the second one.

## What changed

- `wakeword_oww.rs`: after a call (wake word, or a tap on the key) NEXUS waits 4 s for the command (`CALL_WAIT_CHUNKS`). A
  blip that is over again no longer keeps a recording open (`no_command_yet`). Somebody who is just starting to speak is not
  cut off. A short sound at the very start that is followed by quiet is the end of the name (`name_tail`); a sound that goes
  on is the command itself ("Nexus stop" in one breath).
- `recorder.ts`, `orbRuntime.ts`: an empty recording after a call is answered at once, with the orb in place. When a cough ends
  the recording early, NEXUS keeps listening for the rest of the 4 s.
- Unchanged: questions NEXUS asks, Ghost mode, a held key and hands-free typing keep their own times.

## Four more faults the live test found

| What happened | Why | Now |
|---|---|---|
| "Nexus" shortly after a spoken command was ignored | The command and the wake check shared one connection to the speech engine. Its owner thread sleeps between commands, so the check hung until it ran out of time (2 of 2 such calls) | Both run on the runtime that is always awake (`stt::wait_for_request`) |
| "Nexus what time is it" in one breath failed | The end of "Nexus" was written as a list number, "6. What time is it" (5 of 24 recordings) | The number is dropped from commands, not from dictation (`stt::without_list_number`) |
| "Turn on ghost mode" was refused | The screen "corrected" it to "start ghost mode mode" | The correction leaves "ghost mode" alone (`recorder.ts`) |
| "Stop tracking Claude" said there was no shutdown plan, and tracking went on | It was treated as "cancel the shutdown" | It ends the watch and says so (`agent_watch::stop_desktop_watches`) |

## Tested

- 386 Rust tests (voice, key, sound, typing, tracking, webhook) and 1,457 screen tests pass.
- Twelve deliberate breaks, each caught.
- 80 recordings of 40 commands (computer voices) through the real speech engine and the command rules: 79 reached the right
  action. The miss: "track Claude" heard as "track plot". Median 509 ms per recording, longest 1,042 ms.

Live in the test copy, computer voices played into the microphone path:

| Case | Before | After |
|---|---|---|
| "Nexus", then silence | 17.5 s, orb gone and back (owner's log) | 4.0 to 4.1 s, one recording, orb stays (5 calls) |
| Command 2 s after the call | – | understood |
| Command 3.2 s after the call | – | understood (2 calls) |
| A cough after 1 s | – | 4.8 s, orb stays (2 calls) |
| "Nexus what time is it" in one breath | wrong answer | right (4 of 4) |
| "Nexus" right after a command | ignored | woke |

Sixteen commands were spoken and carried out: time, battery, free space, which agents run, is Codex working, track and stop tracking
Claude, reminder, timer, mail, meetings, WhatsApp, Ghost mode on and off. Shut down and restart were understood and refused, because power
commands are switched off in the test copy.

## Not tested

- The owner's own voice and room; the talk key held by a finger.
- Not carried out, only recognised, because they would touch the owner's windows, music, screen or files: lock, open and close
  apps, music, volume, brightness, WhatsApp chat, screenshot, minimise, close tab, scroll, typing, reopen yesterday, screen
  question, maps, web search, clear notifications, alarm.
- While another program uses the microphone, NEXUS ignores its name on purpose. Five calls in these runs fell into such a moment.
