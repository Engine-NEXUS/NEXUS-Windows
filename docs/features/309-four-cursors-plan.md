# 309: Four cursors that work together (research and plan, 2026-12-29)

**The owner's idea:** blue, red, green and yellow cursors fly out of the orb, each to its own button, and press in the right order, or at the same time where that is possible. No time lost with one mouse
moving from place to place.

**Answer: yes, it can be built, on Windows first.** The cursors are drawn by NEXUS. The presses do not go through the mouse but straight to the button. There is no way to get four real Windows mice.

## What the systems allow

| | Several real mice | Pressing without the mouse |
|---|---|---|
| Windows | No. [SendInput](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput) puts everything one after another into one mouse and keyboard stream | Yes, through UI Automation, in every program that names its buttons. NEXUS already does this in `desktop_native.rs` |
| Linux, older desktops (X11) | [Yes](https://en.wikipedia.org/wiki/Multi-Pointer_X), but programs that do not know it treat them as one | Yes, through AT-SPI |
| Linux, newer desktops (Wayland) | Not settled, differs by desktop | Yes, through AT-SPI |
| Mac | No | Yes, through Accessibility |

## Measured on the owner's laptop, 2026-12-29

Four presses in small test windows, middle of 40 rounds (8 in the slow program). A compile was running at the same time. 768 of 768 presses arrived.

| Four presses | One after another | At the same time |
|---|---:|---:|
| With NEXUS's moving mouse (from its fixed times: 550 to 750 ms way + 100 ms rest each) | 2,600 to 3,400 ms | not possible |
| Without mouse, same window | 41 ms | 22 ms |
| Without mouse, four programs | 22 ms | 32 ms |
| Without mouse, same window, program needs 100 ms per press | 473 ms | 455 ms |
| Without mouse, four programs, each needs 100 ms per press | 468 ms | **144 ms** |

- **The big win is not using the mouse** (over 60 times faster). It comes with one cursor too.
- Pressing at the same time helps only in **different programs**. One window handles its presses one after another.
- The slowest part is something else: in larger tasks the thinking of the AI takes [75 to 94 % of the time](https://arxiv.org/html/2506.16042v1). So the AI must plan **several steps in one answer**. That is where four cursors save
  real time.

## Does it exist already?

Partly. Several cursors on a screen are not new.

| | What it does | What it does not do |
|---|---|---|
| [agent-desktop](https://github.com/vercel-labs/agent-desktop) (Vercel, Apache-2.0, Rust, 29,682 stars) | One coloured cursor per AI agent on Windows, Mac and Linux. They travel at the same time | "Their actions take turns", in its own words. One cursor per agent, not several for one spoken request |
| [Novastart](https://novastart.com/) | Says up to 10 agents have their own cursor and keyboard, inside its own canvas system. A press release; no independent test found | Works in its own environment, not on the normal Windows desktop |
| Benson, opensky | One own drawn pointer | One only |
| [ParaGUIBench](https://arxiv.org/abs/2607.22689) (research) | Several workers on **separate** computers: 46.4 % of tasks done, 12.9 points more than the best single one, about half the steps | Not on one desktop |

**What I did not find anywhere:** one spoken request, one plan, several cursors already waiting at the next buttons of the user's normal desktop, pressing together where that is safe. That is what NEXUS can build. Not found
is not proof that nobody has it.

## How it works

1. **Plan.** One request becomes steps. Each step says what must be finished before it: `Step { id, program, target, action, after: [ids], risky }`.
2. **Place.** Up to four cursors leave the orb and fly to the next targets that are **already visible**. If a button only appears after an earlier press, its cursor waits next to the window and jumps there
   as soon as the button exists. It never guesses a place.
3. **Press.** A step runs when everything in `after` is done and checked. Different programs: together. Same window: in order.
4. **Check.** After every press NEXUS looks whether it had an effect. If not, the cursors behind it stop. They do not carry on blindly.
5. **Go home.** The cursors return to the orb.

The animation never delays the work: a press does not wait for a flying cursor. When the press is faster, the cursor shows a short ring at the place where it happened.

| Colour | Shape besides the colour |
|---|---|
| Blue, red, green, yellow | number 1 to 4 at the cursor, so it also works for colour-blind people |

### Rules

- **Something risky** (send, pay, delete, a password): all other cursors stop, and NEXUS asks first.
- **One keyboard.** Text goes straight into a box where the program allows it. Otherwise one cursor types and the others may only press things that do not take the focus.
- The owner's mouse, keyboard or "stop" stops all four at once.
- NEXUS presses only when the button is the expected one. If unsure, it asks. **"Never misses" cannot be promised; "never presses the wrong thing silently" is the goal that is tested.**

### Pictures and video

Buttons, menus and sliders: yes. The picture or the timeline itself has no buttons, so four cursors cannot drag there at the same time.

| Program | Better way |
|---|---|
| Photoshop | its own commands: [batchPlay](https://developer.adobe.com/photoshop/uxp/2022/ps-reference/media/batchplay) takes a whole list at once (crop, resize, colours) |
| DaVinci Resolve | its own commands, but control from outside needs the paid Studio version |
| Paint, simple editors | the one real mouse for dragging, the other cursors for the buttons |
| Canva, Figma | buttons through the page; drawing only with the one mouse |

The cursors still show where something happens.

## Data

No AI has to be trained to find the buttons: the program tells NEXUS where they are. The order and timing need tests, not training.

| Test | Amount |
|---|---:|
| Simulated plans with random order, slow programs, vanishing buttons, windows that pop up, the owner grabbing the mouse | 1,000,000 |
| Page and program layouts from control lists: mail, meetings, social media, shops, forms, editors, Office, Settings | 300, each in several sizes |
| Real runs with four cursors on GitHub's Windows machine | 300 |
| Rules broken on purpose (wrong order, no check, no stop) | all noticed |

More than a million adds little here: the number of different layouts matters more than repeats.

**Good enough when:** no press before the step it depends on, no press on a wrong control, every stop reaches all four within 100 ms, and a plan over four programs takes at most half the time of the
same plan with one cursor.

## Who builds it

- Session 2 of [plan 305](305-three-cloud-sessions-plan.md): pressing without the mouse, the four hands (`hands.rs`: place, order, press, check, stop) and drawing them on the stage.
- Session 3: the AI answers with several steps and says what depends on what.
- Both use the `Step` above. Windows only for now. `hands.rs` itself knows nothing about Windows, so Mac and Linux can follow.
- Behind a setting, off until a live run on the laptop.
- `agent-desktop` may be used (Apache-2.0, Rust, seen at `433a9ca`), with a row in `THIRD_PARTY_NOTICES.md`. The owner wants an own design, so mainly for how it finds and presses controls.
