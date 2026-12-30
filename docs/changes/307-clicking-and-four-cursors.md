# 307: Clicking, and four cursors that work together

Status 2026-12-29: built and tested in a simulation and on GitHub's Windows machine, branch `claude/307-clicking-four-cursors`. **Not run on the owner's laptop**, not in the daily copy.
Plans: [305](../features/305-three-cloud-sessions-plan.md), [309](../features/309-four-cursors-plan.md).

## What was wrong

- "Click ..." knew the name of a button and little else. "The blue button next to search", "the second reply" or "that one below" did not work.
- NEXUS pressed with the moving mouse first, which is slow and takes the mouse away from the owner.
- It said that it had pressed, without looking whether anything happened.
- "Restart now", "End task", "Sign out" and "Shut down" were pressed without a question.
- Only one thing could be pressed at a time.

## What changed

**Clicking**

- **It reads the whole window** (`control_tree.rs`): names, states, menus, date boxes, tables, and the words beside a box that has no name. Where a program names nothing, the words are read from the picture.
- **It chooses from the sentence** (`click_target.rs`): name, colour, place, number, neighbour, "that one below". When two fit, it asks which one. A misheard name that is only close is asked about too.
- **The program's own way first, the mouse second** (`desktop_hands.rs`). After each press it looks for an effect, and says so when there was none.
- Double click, right click, drag, scroll to something, tick a box, choose in a list, fill a box.
- **What costs something asks first** (`needs_yes.rs`): also restarting, signing out and ending a program.

**Four cursors** (setting "Four cursors", **off** until the owner turns it on)

- "Click save in Notepad and seven in Calculator" becomes steps. Blue, red, green and yellow cursors, also numbered 1 to 4, fly out of the orb to the buttons that are already visible.
- Different programs work together, one window works in order. A step starts only when everything before it is done **and seen to have worked**.
- A button that is not there yet: its cursor waits beside the window. It never guesses a place.
- Anything risky waits until the others are done, then asks.
- The owner's mouse, keyboard or "stop" ends all four.
- The rules are in `hands.rs`, which knows nothing about Windows; `hands_desk.rs` does the pressing. The larger tasks of session 3 can use both: `Hands::new(steps, 4)`, then `hands_desk::carry_out`.

## Tested

| Test | Cases in the last round | First result | Last result |
|---|---:|---:|---:|
| Simulated windows with a request | 4,000,000 on 253 layouts | 80.9 of 100 (made pages), 86.6 (real programs) | 98.98 of 100; wrong press 0.49; middle 0.4 ms |
| Two controls fit, it must ask | 100,000 | 96.2 of 100 | 98.90 of 100; guessed 0.95 |
| Wordings | 50,000 | 97.4 of 100 | 99.8 of 100 |
| Simulated cursor plans | 1,000,000 on 321 layouts | 99.95 of 100 | no mistake |
| Layouts kept aside, never looked at for repairs | 300,000 | 97.95 of 100 (pages), 95.74 (programs) | 98.05 (pages), 96.04 (programs); wrong press 0.68 and 0.98 |
| Real clicks on GitHub's Windows machine | 1,007 | 87.0 of 100 | 99.6 of 100, middle 129 ms, 90 of 100 under 429 ms |
| Four cursors on the same machine | 300, and 60 with slow programs | 77 of 100 | 300 of 300 and 60 of 60; 72 stops, slowest 20 ms |

The last rounds used new numbers for the random choices, after the last repair of the rules that choose.

**What each real round found**

| Round | Clicks right | Main faults, then repaired |
|---|---:|---|
| 1 | 878 of 1,009 | controls behind a dialog, options that Edge only moves the keyboard to, risky names without a question |
| 2 | 932 of 1,001 | the Settings page was not loaded yet, lists that only light up a row |
| 3 | 919 of 1,004 | the same (nearly the same code) |
| 4 | 969 of 1,002 | "the blue button": the blue line around the button with the keyboard |
| 5 | 980 of 1,010 | drop-down lists of older programs were never told of the choice; black letters with coloured edges taken for blue |
| 6 | 1,003 of 1,007 | "tick over 50" |
| 7 | 999 of 1,001 | two pages with doubtful names, left as they are |
| 8 | 1,009 of 1,012 | the same |
| 9 | 1,002 of 1,002 | nothing |
| 10 | 1,007 of 1,007 | nothing |
| 11 | 779 of 1,011 | a window of the test machine took the front during the form (18 of 250 there); NEXUS rightly pressed nothing. All other programs: 761 of 761. The test now fetches its form back and names the intruder |
| 12 | 1,003 of 1,007 | the form 250 of 250 again; "the second summer link" is asked about, though it is clear |

| Round, four cursors | Plans right | One plan | Main faults, then repaired |
|---|---:|---:|---|
| 1 and 2 | 230 and 227 of 300 | 1.9 to 3.1 s | a press counted as done when only the keyboard had moved: Calculator lost digits |
| 3 | 38 of 40 | 5.0 s | the same, smaller |
| 4 and 5 | stopped after 60 minutes | | a thread let go of its window too late, and all others stood still |
| 6 to 9 | 100 of 100 each | 1.9 s, then 1.0 s | the whole window was read again after every press |
| 10 (full) | 360 of 360 | 1.1 s | none |

- Ten rules were broken on purpose in a copy (wrong order, no check, no stop, no question and others): **all ten were noticed**.
- Rust tests on GitHub's Windows machine: 4,648 passed, 1 failed (`a_closed_port_is_noticed_at_once`, which already failed on the starting branch: something on that machine uses port 80).
- `node scripts/clicking-harness/check.mjs` runs a quick version (40,000 windows, 40,000 plans) with the other checks.

## Not tested live

- Anything on the owner's laptop, with a real voice, or in the owner's own programs.
- Reading words from the picture in a program that names nothing.
- The flight of the cursors over the real stage (seen only as a picture of the web page), and more than one screen.
- Firefox, WhatsApp, Discord, Spotify, Office.
- Programs that run as administrator: Windows does not let NEXUS press there.

## Still wrong

- **Four cursors do not take half the time of one.** In fast programs they take 0.93 of it, in programs that need 150 ms for each press 0.77 (0.66 in the round before). Windows lets one program read only one older window at a time, about 2 ms for each
  part of it, so the first look at four windows is not faster than one after another. What helped both: a plan now takes 1.0 s, where it took 1.9 to 5.0 s (the test machines are not equally fast). Reading in a helper process for each window could go further.
- In the simulation 0.5 of 100 requests press a wrong control (1.0 on the real programs kept aside). Weakest: "beside" (97.2), a misheard name (97.3), counting (98.4).
- A program that changes something by itself just after a press (a clock, a running download) can make a press without effect look like one that worked.
