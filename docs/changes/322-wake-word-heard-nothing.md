# 322: The wake word heard nothing

Date: 2027-01-02. The owner called "Nexus" many times and nothing happened. Two causes, both repaired in the code.

## What was wrong

**1. The microphone gave only zeros.** NEXUS opened it as an ordinary recording. Windows then sends the sound through the
noise filter of the driver, and on this laptop that filter cuts everything away, also a voice. The same room in the same
seconds, by the way the microphone is opened:

| | quiet room | "Nexus" from the laptop speakers, loudest 0.1 s |
|---|---:|---:|
| ordinary recording (NEXUS until now) | 0.0000 | 0.0000 |
| without the filter | 0.0008 | 0.0056 |
| as "speech" | 0.0021 | 0.0262 |
| as "call" | 0.0134 | 0.0516 |

The log of that day says the same: 6,979 of 7,023 loudness lines are 0.0000. The existing recovery only reopened the
microphone the same way. The rebuild of that day was not the cause: the sound had stopped before it.

**2. A soft call was thrown away by the second check.** With no working cloud key the local speech engine reads the words. It
gets the sound as soft as it came and writes nothing at all for a soft "Nexus". An empty text counted as "something else" (the
call of 13:03, which the wake model had given 0.729).

## What changed

- `mic_stream.rs` opens the microphone without the filter, which `cpal` cannot ask for. It takes the rumble below 100 Hz away
  and makes the sound four times louder, so that all loudness limits of NEXUS (end of speech, interruptions) still fit. If that
  way does not open or gives only zeros, the "speech" way is tried, then `cpal` as before.
- `mic_probe.rs` and the recovery: a filter that swallows the room is left out instead of being opened again and again.
- The second check reads a soft call as loud as a normal one (`loud_enough`), in both readings.

## Tested

Four test calls by computer voices ("Nexus", "Hey Nexus") were mixed into the real noise of the room, recorded through the new
way, at six loudness levels from very soft (0.003) to loud (0.1). Then the real wake engine and the local speech engine judged them.

| | |
|---|---:|
| wake model finds the call (limit 0.68) | 24 of 24 |
| local speech engine reads "Nexus", sound as it came | 20 of 24, empty for the 4 softest |
| the same, made louder first | 24 of 24 |
| words that sound alike and got past the wake model, read rightly ("Texas", "Lexus", "Netflix") | 21 of 21 |

## Not tested

- **No human voice yet.** The calls come from computer voices; the four calls are also few. The owner has to call it on the laptop.
- How many false wakes a whole day with the unfiltered sound gives.
- Calling while loud music plays from the laptop: the filter of Windows also removed echo, now only NEXUS's own echo removal does.
- Microphones of other laptops and headsets.
