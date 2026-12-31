# 311: Plan: agent tracker, setup, routine, mail accounts, and the good parts of Benson

Written 2026-12-30. **A plan. Built so far: the first row of step 1.** Speech and clicking go on in plan [313](313-speech-and-clicking-to-4-5-plan.md). Stars are estimates; 4 needs a live run on the laptop.

## The limit for all of it: memory

The running NEXUS was measured on 30 December: **798 MB** in all (private memory).

| Part | MB |
|---|---:|
| Speech engine (`stt_server.py`) | 372 |
| Windows of the screen (WebView2, 7 processes) | 270 |
| NEXUS itself | 155 |

Rule: no step may leave NEXUS above 800 MB at rest. Each step is measured before and after in the test copy, and one that costs
more is switched off by default or dropped. Nothing new stays loaded all the time.

## Can Benson be put into NEXUS?

It may be: Benson 2.0 has the MIT licence, and its licence line goes into `THIRD_PARTY_NOTICES.md`. It cannot be plugged in
whole. Its Windows version is written in C#, NEXUS in Rust. Running both would mean two microphones, two brains and a second
program in memory. So its rules, word lists and tests are carried over to Rust, one part at a time. That was already done for
clicking, safety and larger tasks.

| Area | NEXUS now (307 and 308 joined) | Benson | What to take over | Goal |
|---|---:|---:|---|---:|
| Setup | 2 | 4 | Few pages, sign in instead of keys, download later in the background | 4 |
| Larger tasks | 3 | 4 | First run with a real AI model; then "watch this window and tell me when it is done" | 4 |
| Wake by name | 3 | 3.5 | Its rules for "was that said to me?" | 4 |
| Undo, repeat, remember | 3 | 3.5 | "Save that as a skill"; "every weekday at 9" | 4 |
| Mail, calendar, memory | 3 | 2.5 | Nothing: own work, step 3 and 4 | 4 |
| Speech to text | 3.5 | 4 | Session 306 is on it. Also measure Benson's small recogniser (17 MB file) with Indian voices | 4 |
| Windows and clicking | 3.5 | 4 | Done with 307; needs the live run | 4 |
| Coding agents, GitHub | 3.5 | 1.5 | Nothing: step 1 | 4.5 |
| Look and settings | 3.5 | 4 | Step 2 | 4 |
| Size and memory | 3.5 | 4 | The limit above | 4 |

Not taken over: mini apps, images and the background browser. Each one needs another browser window in memory.

## Step 1: the agent tracker

**Found:** NEXUS remembers the process of an agent and lets go when that process ends (change 283). For Antigravity this is the
main process of the app. A desktop app may go on in the background after its window is closed; then the process lives and the
icon stays, for up to 15 minutes. This fits what the owner sees. **It is not proven yet:** the log of 29 and 30 December holds
no closing of Antigravity. The first task is to watch one.

| What | How |
|---|---|
| App closed, process still there | An agent that had a window and has none any more for 3 seconds counts as closed. A minimised window is still a window. Terminal agents keep today's rule |
| Work in the cloud | A card with a small cloud on the icon. It shows while the app of that agent is open and goes when the app is closed, as the owner asked. The work in the cloud itself goes on |
| Codex | `codex cloud list --json`: official, marked experimental. Needs its command line program, which was not found on this laptop |
| Claude | No official way to list cloud sessions was found. But each one pushes a branch `claude/…` to GitHub, and NEXUS already watches GitHub. So: last push and result, not every step |
| Antigravity | No official way known; to be looked for |

**Done on 30 December, first row** ([change 312](../changes/312-closed-app-leaves-the-bar.md)): built and tested with a real program and real windows, not yet with the owner's apps. Cloud work is open.

Test: open and close each agent ten times, also minimised, with two windows, and with a crash. Good means: the icon is gone
within 5 seconds, and never while the agent is visible.

## Step 2: setup and icons

Today: 7 pages, then a tour of 5. Skydive, by the guides on the web: open it, choose the microphone, allow two things, start.

| Page | What is on it |
|---|---|
| 1. Hello | The name to call you. One button |
| 2. Connect | One tile per service with its own logo: Gmail, GitHub, Claude, ChatGPT, Gemini, Groq, Spotify, WhatsApp. One press, sign in, a green tick. Every tile can be skipped |
| 3. Try it | Say "Nexus, what time is it?" The microphone is tested by that |

- Voice training, voice, privacy details and the tour move to the Command Hub.
- One line of text per tile. A small "i" opens the details.
- Tiles for coding agents appear only for those that are installed.
- 98 logos are there already, among them Gmail, GitHub, Claude, Codex, Gemini and Antigravity. The logos of the AI
  services are kept in a second list (`ApiKeyIcons.tsx`), and setup draws its own two. One list of logos for setup, settings, cards and messages, and a test that fails when a service has none.
- "Sign in with ChatGPT" exists for open-source apps (Benson uses it): no key to copy. It needs Plus or Pro and is slow.
- What must still be said, one line each: spoken commands go to Groq and screenshots to Google when those are connected;
  window titles are kept for 7 days on this computer, with a switch.

Test: a fresh Windows account, from the download to the first answer, with a clock. Goal: under two minutes.

## Step 3: knowing the routine

**What NEXUS knows today:** apps and music you start again and again, your mails and dates, and what you told it. Not when
you get up, when you stop, or why you shut down. The window records of the last 7 days (see the table at the end) hold the times
already, so no second recorder is needed: only a small daily summary that is kept longer.

**New, on this computer only, encrypted, with a page to see and delete it:** first and last use of each day; at each shutdown the
time, the battery, the charger, and how long the laptop then stayed off. After two weeks NEXUS knows usual times.

The owner's example, "shut down the laptop" at 9 in the evening:

| Situation | What NEXUS does |
|---|---|
| Usual time | Shuts down as today |
| Unusual time, battery low, no charger | "Battery is at 6 percent. Shall I hibernate, so everything is still open after charging?" |
| Unusual time, battery fine | Shuts down as today. No question |
| An agent is working | Says so first, as today |

- An order stays an order: at most one question, and "just do it" ends it for good.
- It also learns at how many percent you usually plug in, and warns shortly before. Today's battery guard exists and is off.
- A day plan ("make my schedule") comes from the calendar, open mails and the usual hours. NEXUS proposes, the owner accepts;
  only then does it write into the calendar.

Test: made-up lives of many people (night workers, students, two sleeps a day), before one real day is used.

## Step 4: all mail accounts

NEXUS can already hold several Google accounts and reads mail from every one that allowed it. The calendar uses only the main
one. New:

- "Add another account" beside the Gmail logo; a name and a colour for each ("private", "shop project").
- "Any mail in the project account?", "send it from my private one". Calendars of all accounts.
- First reading only. Sending, deleting and moving always ask, and name the account.
- The owner signs in to each account themself, in the browser. NEXUS never sees a password.
- Google may warn that the app is not verified, and may ask for the sign-in again after some days while the project is in test
  mode. To be checked first, because it decides how pleasant many accounts are.

## Does NEXUS track the user?

| What | Today |
|---|---|
| The screen | Only looked at when a command needs it. No recording |
| Which window is in front | **Yes, on by default** (`memcoreActivity`): every 30 seconds the program, the window title and the page address without its search part. Kept 7 days, encrypted, on this computer. Banks and password managers are left out. It is what "where did I leave off?" uses |
| Which programs are open | **Yes, on by default** (`memcoreSession`): once a minute, to open them again after a restart. On this computer, encrypted. Private browser windows are left out |
| Minutes per program | Only after you switch it on under Device Links |
| What you ask | Yes, on this computer, for memory |
| Your voice | Listens for the name on this computer. The command after it goes to Groq when that is set up |
| Getting up, stopping, charging | Not worked out. Step 3 |

In the code, the window records are read in two places only, the greeting and "start my activity", both on the computer.
**The setup does not say this today:** its privacy page only has "Your memory, encrypted". Step 2 adds one line with a switch.

## Order

1. Agent tracker: small, and seen every day.
2. Setup and icons: from 2 stars, the largest gap.
3. Live run of clicking and larger tasks with a real AI model.
4. Routine and shutdown.
5. Mail accounts.
6. The parts of Benson: wake rules, skills on a timetable, watching a window.

Each step: build, test in the separate copy, measure the memory, live run with the owner, then the daily copy.

Sources: [Benson 2.0.0](https://github.com/kenveroworks/benson/releases/tag/v2.0.0),
[how Benson works](https://github.com/kenveroworks/benson/blob/v2.0.0/docs/how-it-works.md),
[Codex commands](https://learn.chatgpt.com/docs/developer-commands),
[Claude Code on the web](https://code.claude.com/docs/en/claude-code-on-the-web),
[Skydive on Windows](https://www.digit.in/news/general/chatgpts-skydive-computer-control-now-available-on-windows-here-is-how-to-set-it-up.html).
