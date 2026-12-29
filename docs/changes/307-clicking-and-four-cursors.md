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

Interim numbers; the closing round is still running.

| Test | Cases | First result | Last result |
|---|---:|---:|---:|
| Real clicks on GitHub's Windows machine | 1,007 | 87.0 of 100 | 99.6 of 100, middle 112 ms |
| Four cursors on the same machine | 100 runs | 77 of 100 (300 runs) | 100 of 100, slowest stop 17 ms |
| Simulated windows with a request | 3 of 4 million | 80.9 (made pages), 86.6 (real programs) | 98.98 of 100, wrong press 0.49 |
| Wordings | 50,000 | 97.4 of 100 | 99.8 of 100 |
| Simulated cursor plans, 321 layouts | 1,000,000 | 99.95 of 100 | no mistake |
| Kept aside, never used for repairs | | 97.95 (pages), 95.74 (programs) | |

Ten rules were broken on purpose in a copy (wrong order, no check, no stop and others): all ten were noticed.

## Not tested live

- Anything on the owner's laptop, with a real voice, or in the owner's own programs.
- Reading words from the picture in a program that names nothing.
- The flight of the cursors over the real stage (seen only as a picture of the web page), and more than one screen.
- Firefox, WhatsApp, Discord, Spotify, Office.
- Programs that run as administrator: Windows does not let NEXUS press there.

## Still wrong

- Four cursors take about as long as one (1.03 times; 0.90 when every press is slow). The goal is half.
- In the simulation about 0.5 of 100 requests still press a wrong control.
