# 268b: NEXUS and bungeejump, feature by feature (2026-12-27)

Belongs to [plan 268](268-ghost-mode-without-waiting-plan.md). bungeejump at commit `bec5979`.

## How the stars were given

- **NEXUS** without a mark: from our own list, [feature-ratings.md](../testing/feature-ratings.md) (rows that combine several entries use the
  closest one). With `*`: my estimate for this comparison, from the code and this week's checks.
- **bungeejump**: always my estimate, from its code, its documents and the results it reports. **It was never run here**, so
  4 stars is the most it can get, and only where it reports live tests. Most other rows get 3 or less.
- 5 = proven in daily use, 4 = works, tried live, 3 = built and tested, 2 = weak or partly there, 1 = barely there, none = missing.
- "Plan" is the step in plan 268 that closes the gap. "–" means no step is planned.

## Result

| Group | Features | NEXUS | bungeejump |
|---|---:|---:|---:|
| Hearing you | 11 | 2.5 | 2.9 |
| Controlling the laptop | 20 | 2.2 | 3.0 |
| Safety | 4 | 2.5 | 3.5 |
| Being an assistant | 11 | 3.0 | 1.2 |
| The app itself | 8 | 2.4 | 2.8 |
| **All** | **54** | **2.5** | **2.6** |

**Updated the same evening** (changes 286 to 288): local speech to text 2.5 → 3, wake word 2 → 3, noticing the end 2.5 → 3. NEXUS over all
rows: 2.46 → 2.50; bungeejump: 2.63. None of the steps of plan 268 is built. More projects: [268c](268c-nexus-and-the-other-open-projects.md).

The averages count every row the same, so they depend on which rows are in the list. The single rows say more.

## Hearing you

| Feature | NEXUS | bungeejump | What we miss, or do better | Plan |
|---|---|---|---|---|
| Speech to text, on this laptop today | ★★★ 3 | ★★½ 2.5 | NEXUS ahead since change 286: about 0.5 s per command; bungeejump's fast version needs an NVIDIA card | 5 |
| Speech to text, at its best | ★★★★ 4 | ★★★★ 4 | Even: NEXUS with a working Groq key, bungeejump with an NVIDIA card | 5 |
| Wake word | ★★★ 3 | ★★★ 3 | Even since change 287; bungeejump looks for "Bungee" in the recognised text | plan 270 |
| Talk key | ★★★½ 3.5 | ★★★ 3 | Missing: press twice for hands-free | – |
| Noticing that you have finished | ★★★ 3 | ★★★ 3 | Even wait (0.4 s); bungeejump also filters noise first | 5 |
| Your words live on screen | ★★★ 3 | ★★★ 3 | NEXUS has it, switched off; bungeejump needs the graphics card | – |
| "Did you say …?" when unsure | ★★ 2* | ★★★½ 3.5 | NEXUS has a check for unsure speech, switched off; no second listen | 5 |
| Names on screen help the hearing | none* | ★★★½ 3.5 | Missing | 5 |
| Ignoring side talk and TV | ★★½ 2.5 | ★★★ 3 | Weaker | – |
| Knowing your voice from others | ★★½ 2.5 | none | NEXUS only | – |
| Commands in other languages | ★½ 1.5* | ★★★ 3 | Commands are English only | 5 |

## Controlling the laptop

| Feature | NEXUS | bungeejump | What we miss, or do better | Plan |
|---|---|---|---|---|
| Open, close and switch apps by name | ★★★★ 4 | ★★★★ 4 | Even | – |
| "Close it", "close everything", "close the others" | ★ 1* | ★★★★ 4 | Missing | 3 |
| Move and place windows | ★★½ 2.5 | ★★★ 3 | Missing: corners, other monitor, naming the app | 3 |
| Tabs by name, "go back twice" | ★★½ 2.5* | ★★★ 3 | Tab numbers work; names and counts do not | 3 |
| Keys, scroll, zoom, copy, paste | ★★★ 3 | ★★★ 3 | Even | – |
| Volume, brightness, Windows settings | ★★★ 3* | ★★★ 3 | Even; NEXUS also has brightness | – |
| Click a button by its name | ★★★ 3* | ★★★★ 4 | Works, but hardly tried live | 3 |
| Click where no names can be read | ★★½ 2.5 | ★★★ 3 | NEXUS checks text and picture against each other, but is little tried | 4 |
| Speed of actions on screen | ★★½ 2.5* | ★★★★ 4 | Fixed pauses in browser and app-opening code | 3 |
| Several steps in one sentence | ★★★ 3 | ★★★½ 3.5 | One unknown step stops the whole sentence | 3 |
| Larger tasks ("subscribe to …") | ★½ 1.5* | ★★★½ 3.5 | Built, switched off, never run live | 4 |
| Correcting it halfway ("no, the other one") | ½ 0.5* | ★★★ 3 | Missing | 4 |
| Undo, reopen, do it again | ★ 1* | ★★★★ 4 | Files only, plus Ctrl+Z | 3 |
| Remembering steps that worked | none* | ★★★½ 3.5 | Missing | 4 |
| Typing what you say | ★★★½ 3.5 | ★★½ 2.5 | NEXUS ahead | – |
| Files by voice, with undo | ★★★★ 4 | ★½ 1.5 | NEXUS ahead | – |
| Working without taking your mouse | ★½ 1.5* | ★★½ 2.5 | Spotify only so far | 4 |
| Drawing and design (Paint, Figma) | none* | ★★½ 2.5 | Missing | 7 |
| Music | ★★★ 3 | ★★½ 2.5 | NEXUS ahead | – |
| Mouse by hand gestures | ★★★ 3 | none | NEXUS only | – |

## Safety

| Feature | NEXUS | bungeejump | What we miss, or do better | Plan |
|---|---|---|---|---|
| Emergency stop | ★★★ 3* | ★★★★ 4 | Same idea (we need Esc twice, they need it once); they report a timing, ours was never tried live | 2 |
| Asking before risky steps | ★★★ 3* | ★★★½ 3.5 | Ghost refuses such clicks instead of asking | 2 |
| Ignoring orders hidden in web pages | ★★½ 2.5* | ★★★½ 3.5 | Never tested by attack | 4 |
| Show me first, or only point (guide, dry run) | ★½ 1.5* | ★★★ 3 | NEXUS can point during a screen tour, not for a command | 7 |

## Being an assistant

| Feature | NEXUS | bungeejump | What we miss, or do better | Plan |
|---|---|---|---|---|
| Spoken answers | ★★★★ 4 | ★ 1 | NEXUS ahead; bungeejump answers in text on purpose | – |
| General questions | ★★★ 3 | ★★ 2 | NEXUS ahead | – |
| Questions about the screen | ★★★ 3 | ★★★ 3 | Even | – |
| Questions through the camera | none* | ★★½ 2.5 | Missing | 7 |
| Remembering facts about you | ★★★½ 3.5 | ★★½ 2.5 | NEXUS ahead | – |
| Mail | ★★★ 3 | ★½ 1.5 | NEXUS watches mail; missing: starting a draft by voice | – |
| Calendar, reminders, alarms | ★★★ 3 | none | NEXUS only | – |
| Coding agents | ★★★½ 3.5 | none | NEXUS only | – |
| GitHub | ★★★ 3 | none | NEXUS only | – |
| Maps and travel time | ★★★½ 3.5 | ★ 1 | NEXUS ahead | – |
| Keep awake, shut down after a task | ★★★ 3 | none | NEXUS only | – |

## The app itself

| Feature | NEXUS | bungeejump | What we miss, or do better | Plan |
|---|---|---|---|---|
| Settings | ★★★★ 4 | ★★★ 3 | NEXUS ahead | – |
| Showing what it is doing (orb / pill) | ★★★½ 3.5 | ★★★ 3 | Missing: the current step while it works | 2 |
| Setup and download | ★★ 2* | ★★★ 3 | NEXUS has an old release from August; theirs is a current zip | – |
| Choice of AI model | ★★½ 2.5* | ★★★½ 3.5 | NEXUS: Groq, Cerebras, Gemini; theirs about 10, and local ones | 4 |
| Page with AI use and cost | none* | ★★★ 3 | Missing | 7 |
| Memory use | ★★★½ 3.5 | ★★ 2 | NEXUS about 263 MB; theirs about 2 GB with the graphics card | – |
| Live tests of laptop control | ★★ 2* | ★★★½ 3.5 | Missing: test apps and a guard | 2 |
| Linux and Mac | ★★ 2* | ★½ 1.5 | NEXUS starts on Linux, little works there; their Mac version was never run | – |

## Largest gaps

| Feature | Behind by | Plan |
|---|---:|---|
| Names on screen help the hearing | 3.5 | 5 |
| Remembering steps that worked | 3.5 | 4 |
| "Close it", "close everything", "close the others" | 3.0 | 3 |
| Undo, reopen, do it again | 3.0 | 3 |
| Page with AI use and cost | 3.0 | 7 |
| Correcting it halfway ("no, the other one") | 2.5 | 4 |
| Drawing and design (Paint, Figma) | 2.5 | 7 |
| Questions through the camera | 2.5 | 7 |
| Larger tasks ("subscribe to …") | 2.0 | 4 |
| "Did you say …?" when unsure | 1.5 | 5 |
