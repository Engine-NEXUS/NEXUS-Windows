# 295: One place decides what needs a yes

Status 2026-12-28: built, tested and run live in the separate test copy; in the daily copy since 00:53 (build `a8c04484d05f50cd`). Nothing committed.

## What was wrong

Six places in the code decided on their own whether NEXUS asks first, and a new command could forget it. Of 40 risky requests
(`src-tauri/tests/fixtures/needs_yes/requests.tsv`) 18 ran without a question. Examples: "approve pull request 5", "block rahul on
Instagram", "cancel all my reminders", pressing "Don't save" or "Book now", and "click the second one", which pressed anything, even Delete.

## What changed

- New `needs_yes.rs`. Every spoken command is rated there, and a new command does not compile until someone rates it.
- **Asks now:** blocking someone on Instagram, forgetting a stored fact, cancelling two or more timers or reminders at once, and in
  GitHub: approve, comment, open a pull request, update a branch, publish a release, run a workflow again.
- **Buttons:** opensky's word lists (395 words and phrases in many languages). Of 344 test names that pay, delete, send or agree, the
  old lists caught 77, now all 344. Buttons on the old list are still never pressed; paying ones that only the new list knows are left to
  the owner too; the others get a question. After the yes, NEXUS presses only if the same window is in front and the same button is there.
- "Click the second one" and "click 12" go through the same check.
- **Steps planned by a model** never get a question: such a press is refused. In a terminal also pasting and commands that
  delete or change rights (word list from DeskDive).
- The record on the Actions page now says "asked", "confirmed" or "declined". Before, it said "allow" for these.
- An old question does not count any more once another command was given: "yes" then does nothing.

**Not asked in Ghost mode:** there NEXUS obeys at once, as AGENTS.md says. Buttons that send, delete or pay stay blocked for
"click the second one" and "click 12".

## Speed and memory

A name is checked in about 0.06 ms. The lists load once, in about 150 ms and 12 to 20 MB, and only when a click is first asked for, while NEXUS
is still looking for the button.

## Tested

- The 40 requests: none runs without a yes (automated test). 595 button names with opensky's own answers: all the same.
- Rust tests of the touched parts (2,305), and live by text and voice in the test copy: asked, "no" kept everything, "yes" (once spoken)
  carried it out, a planned press on "Subscribe" and "Leave without saving" was refused.

## Real buttons (2026-12-28, 12:50)

The test copy ran on the owner's visible screen, against a small window whose eight buttons only count presses. One run, 26 of 26 right:

- "Next" was pressed at once; "Delete" and "Send" were never pressed.
- "Don't save", "Subscribe", "Overwrite", "Leave without saving": asked, "no" pressed nothing, "yes" pressed exactly that button. One of the
  yeses was a recorded voice.
- By name, by place ("the second one") and by number ("show numbers", "click 3").
- Button renamed, or another window in front, between the question and the yes: nothing was pressed, and NEXUS said why.
- The question came after 0.07 to 0.14 s. The very first click took 2.0 s in this slow test build.

Not covered: windows of other programs (browser, Office), and the owner's own voice.

## Not tested live

- A yes to one of the new GitHub questions. The questions and a spoken "no" were seen live with change 296.
- A real block on Instagram.

## Seen, not changed

- Right after a start NEXUS may have a question open. "Remember my shelf number is 7" was then taken as an unclear answer ("was that a
  yes or a no?") and had to be said again.
- "Send an email to rahul saying hi" is understood as a WhatsApp message to "an email to rahul". It asks before sending.
