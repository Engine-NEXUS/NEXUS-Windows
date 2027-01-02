# 323: Larger tasks understand more, and ask in the right places

Date: 2027-01-02. **In progress.** Nothing here ran on a real desktop yet, so the rating stays at 3.0.

## What changed

- **Sums** (`task_loop/sums.rs`): "open the calculator, multiply 48 by 12 and copy the result into Notepad". NEXUS presses the
  buttons and knows the answer itself, so a display that shows something else is never called done. Also "15 percent of 2400".
- **Copy and paste** of what NEXUS has just written or worked out, and "press enter" as a step of its own.
- **Several lines**: "milk, bread and eggs each on a new line", "type one, press enter and type two".
- **Folders**: "save it on the desktop as groceries" types the whole path and is only done when that path was typed.
- "In capital letters", "write the title …", the recipient of a drafted mail, "the first cell … below it" in a sheet.
- **Several steps are no longer one name**: "open chrome, go to youtube and search for songs" looked for a program of that name.
- **Everyday talk starts no task** (`steps::on_a_screen`): "add salt to the soup", "start the car and check the mirrors".
- **Not understood is said**, for "the newest pdf", "the second tab", "side by side", a calendar entry with a time.

**A safety gap closed:** a text with several lines contains the Enter key, and that sends in a chat box. Such a text now waits for a
yes there, as the key itself already did. In a document it does not.

## Tested

| | |
|---|---|
| Tests of the larger tasks, compiled on their own | 57 of 57 |
| Both simulated desktops | 10 of 10 tests |
| New sentences nobody had looked at, read rightly or honestly called not understood | 35 of 40, then 39 of 40 after the repair |

The second number is the first look at another 40 sentences. About half of them still need an AI model for at least one step.

## Not tested

- The whole program was last compiled with an earlier state of these changes. 542 tests passed and one failed
  (`several_steps_are_not_one_name`); its expectation was corrected, and it did not run again after that.
- The new cases in `task_desktop/real.rs` ("a sum, then a note", "lines on the desktop") never ran on real Windows.
- No real AI model, no real mail, chat or calendar program, no microphone.
