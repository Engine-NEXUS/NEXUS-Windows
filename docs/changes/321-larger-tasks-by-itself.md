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

(The numbers of the large run are added when it is through.)

These are simulated programs. They show that the logic holds, not that every real program behaves so.

**On real Windows** (`larger-tasks-windows.yml`, GitHub's own machine): the same tests now also run without any model, with a new
group of sentences that go through several programs. (Results are added when the run is through.)

**Not tested live:** the app with the microphone on the owner's laptop, and real mail, chat or calendar programs. Ratings stay
as they are.
