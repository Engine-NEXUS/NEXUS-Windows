# 291: "Show numbers", then "click 12"

Status 2026-12-27: built; in the daily copy since the same evening. **Clicking a number has not been run live.** Nothing committed.

## What changed

- New `screen_numbers.rs`, translated from Opensky (`f52d97f`, MIT): a number beside every button, link and field of the window in
  front, at most 48, for 20 seconds, used once. For things whose name nobody can say.
- "Click 5", "five", "number 5" work while the numbers are there. "Click 99" is never guessed. Any other command takes them away.
- A control that sends, deletes, pays or signs in gets no number. Right before the click the window and the control are checked again.
- `stage/NumberBadges.tsx` draws them; clicks go through the numbers.

## Tested

- 3 Rust tests, 2 screen tests.
- Read-only on the owner's window in front: 116 controls read in 124 to 206 ms, 48 numbered.
- In the test copy the numbers are drawn at the right place on a 200 % screen and go away again.

## Not tested

- The whole way "show numbers", "click 2" with a real click: the hidden desktop has no window in front and takes no mouse. NEXUS said so
  there and clicked nothing.
