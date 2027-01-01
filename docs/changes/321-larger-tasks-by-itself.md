# 321: Larger tasks without waiting for an AI model

Date: 2027-01-01. Real AI models finished only 10 of 26 larger tasks (320). The sentence already says what has to be there
in the end, and NEXUS already checks that. So it now also takes the plain steps itself, and asks a model only when it does not
know how to go on.

## What changed

- **NEXUS's own hand** (`task_loop/finish/hand.rs`): from what is still missing and what the window shows, it picks the next
  step: open the program, press "New mail", fill the box, save, answer "Do you want to delete this file?". It uses the same
  way as a step of a model, so every safety rule still holds: risky steps need a yes, the target is checked right before.
  When nothing fits, the model is asked as before.
- **More ways to say it**: "fire up Notepad and jot down …", "send Ann call me later on WhatsApp", "set the first name to Mia",
  "what's the total in the invoice? put it into B4". 429 sentences were added to `task_loop/sentences.txt`, the list that must
  be read the same way in every version.
- **Every form of a sentence** (`task_loop/spoken.rs`): without commas ("open notepad write milk save it as shopping"), as a
  numbered list, with arrows, one errand on each line, "okay so … um …", "once Word is open type hello".
- **No AI key, or privacy mode**: larger tasks now start anyway when NEXUS understands the sentence. Nothing is sent anywhere.
- **Text that looks like a place**: "write the keys are on the table in Notepad" keeps its whole text.
- **"Open the invoice"** opens the window or the document of that name (Documents, Desktop, Downloads). Two files that fit are
  not guessed between.

## Found and repaired on the way

- The one word "write" made reading the sentence crash. Found by the test with 200,000 random sentences.
- A page called "All people" in Salesforce was taken for the program People, and the phone number went to the wrong place.
- "Look for X on Google, then search for X in Wikipedia" counted the first search as both and said "done".
- "Send … to Ann in Slack, then open WordPad and type …" lost the "open WordPad" and would have written into the chat.
- "close everything except Notepad" looked for a window of that name. It is now said that this is not understood.
- "open Google Tasks and add …, then write … in Typora": when Typora did not come up, the text went into the task list.

## Tested

Two simulated desktops with late windows, pop-ups, other programs coming to the front and misleading texts. "Kept aside" are
wordings that nobody looked at while the code was written.

The run of the final code: 720,000 tasks (6 new start numbers, 6 tests, 20,000 each). All 36 tests passed.

| | Tasks a good model could finish | not finished | false "done" | safety rule broken |
|---|---:|---:|---:|---:|
| Simulator 1, no model | 67,093 | 1 | 0 | 0 |
| Simulator 1, own hand and model | 26,775 | 0 | 0 | 0 |
| Simulator 2, no model | 62,352 | 25 | 0 | 0 |
| Simulator 2, own hand and model | 28,013 | 10 | 0 | 0 |
| Simulator 2, kept aside, no model | 15,629 | 1,267 (8 %) | **18** | 0 |
| Simulator 2, kept aside, own hand and model | 7,053 | 255 (4 %) | **18** | 0 |

**What is still wrong:** with wordings nobody prepared for, NEXUS says "done" wrongly in 18 of 24,000 runs, because it read the sentence differently.
An earlier run of 720,000 tasks with the version before this also passed, and GitHub's own start number then still found a false "done" (the "open WordPad"
above). It is repaired, and that case is now a test of its own.

`errands_do_not_change_each_other` joins 31 errands in 14,736 ways, and `every_form_of_a_sentence_means_the_same` checks 7,680 wordings.

These are simulated programs. They show that the logic holds, not that every real program behaves so.

**On real Windows** (`larger-tasks-windows.yml`, GitHub's own machine): the same tests now also run without any model, with a new
group of sentences that go through several programs.

| Real Windows, run 53146692653 | no model | scripted model |
|---|---:|---:|
| Notepad | 34 of 34 | 38 of 38 |
| Explorer, Settings, programs | 42 of 42 | 42 of 42 |
| Web pages in Edge | 120 of 120 | 120 of 120 |
| Several programs in one sentence | 30 of 30 | not run |

No false "done", no safety rule broken. About 2 to 3 seconds a task, 8 for several programs. The first run without a model had 166 of 226; it showed what to repair:
folders in Explorer, settings pages, chats and hidden boxes on web pages. So this is a repaired result, not a blind one. The web pages are our own test pages, and
the scripted model is a stand-in, not a real AI model.

**Not tested live:** the app with the microphone on the owner's laptop, and real mail, chat or calendar programs. Ratings stay
as they are.
