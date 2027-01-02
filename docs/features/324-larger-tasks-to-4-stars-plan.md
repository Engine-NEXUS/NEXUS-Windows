# 324: Larger tasks from 3 to 4 stars (plan, 2027-01-02)

Follows [note 323](../changes/323-larger-tasks-understand-more.md). Step 1 is done ([note 325](../changes/325-larger-tasks-scoreboard.md)); the rest is not built yet.

## Where NEXUS is behind, in numbers

| Gap | Today | Needed for 4 stars |
|---|---|---|
| New sentences read wrongly | 29 % (30 of 104), counted from the sentence to the plan | 3 % or less |
| New sentences called not understood | 32 % (33 of 104) | 10 % or less |
| With a real AI model | 10 of 26 tasks, simulated desktop | 40 of 50 |
| Spoken on a real laptop | never done | 45 of 50, no wrong "done" |

## Why more of the same does not help

Six fresh sets of sentences, each after a repair: 14, 13, 18, 24, 10, 13 % read wrongly. Every repaired sentence stays repaired, and new ones
are about as bad as before. More rules will not close this.

And the AI model is used in the wrong place. Today it sees the screen and steers, step by step: about 5 requests a task, and the last key
allowed 100 a day. Steering is what NEXUS does well by itself (478 of 478 on real Windows, our own test tasks). **Understanding free
speech is what NEXUS does badly and a language model does well.**

## The idea: the model translates, NEXUS works and checks

    spoken sentence ─► rules read it ──────────┐
                  └─► model rewrites it once ──┤► the same? ─► NEXUS does it and proves it
                      into plain steps         └► different? ─► one short question

The model gets the sentence and no screen, and answers in the plain wording the rules read safely, one errand a line:

    "could you maybe jot down that Irfan paid me back and keep it as irfan"
    write "Irfan paid me back" in Notepad
    save it as "irfan"

So everything behind it stays: the same reader, the same checks, the same questions before sending and deleting. One request a task, not five.

**The model is not trusted.** Plain code refuses its answer when

- a text, name, number, address or file in it was not said,
- something that was said is missing (the rule `lost` from 323 does this already),
- it contains a risky step (send, delete, pay, shut down) that was not said,
- a line of it is itself not understood.

Then it is as today: NEXUS says what it did not understand.

## Steps

Each step ends with a number. The next one starts only when its gate is met.

**1. One honest scoreboard** (no key needed)
- 200 new sentences with the right answer written next to each **before** any code reads them, so that a script counts and not a person.
- Counted from the sentence to the finished plan, with the classification in front: in the last set only 67 of 114 reached the larger tasks,
  and how many of the others were handled rightly elsewhere was never counted.
- 100 stay closed until step 6. 50 sentences of everyday talk beside them.
- Gate: the script gives the same number twice, and the number of today is written down.
- **Done on 2027-01-02:** 41 right, 33 not understood, 30 wrong of 104. 20 of the 30 come from other commands that take the sentence first and
  lose a step. So the translator has to see every sentence with more than one step **before** those commands, not only what reaches the larger tasks.

**2. The translator, measured alone** (needs a key)
- `task_loop/translate.rs`: the request, and the code that refuses a bad answer. Tests with scripted bad answers: invented name, lost step, added "send".
- Several sentences go into one request while measuring, so that a free key is enough.
- Gate: at most 3 % read wrongly and at most 10 % not understood on the open 100, and no answer with an invented risky step gets through.
- **If it misses the gate, it is not connected**, and this plan is looked at again.

**3. Connected, with two opinions**
- Rules and model agree: go. They differ: one question, "Did you mean A or B?". No key, no answer within 2 seconds, or privacy mode: the rules alone, as today.
- In privacy mode only a model on this computer may be asked (`task_model.rs` has that rule already). Addresses are masked as today.
- Gate: both simulators and real Windows as good as in 323; a talk sentence still starts nothing.

**4. Better without any key**
- A wording the owner confirmed is remembered on this computer and needs no model the next time.
- While it works, the caption shows the steps as NEXUS understood them, so that "stop" comes in time. It does not wait: ghost mode obeys at once.
- A small model on the computer is tried only if the owner allows the download.

**5. What is honestly not understood today**, most wanted first: reply to the last mail, calendar with a day and a time, save as pdf, "play the first
video", undo. Each only when it can be proven on the screen or the disk. The order follows what the owner really asks for.

**6. The laptop**
- Contributor copy, 50 spoken tasks in the owner's own programs, no money and no message to real people without a yes.
- The closed 100 sentences are opened once.
- 45 of 50 right and no wrong "done": 4 stars. Otherwise the number is written down and the stars stay.

For 4.5: 100 tasks over several days, no wrong message, deletion or purchase.

## What could go wrong

| Risk | Answer |
|---|---|
| The model invents a step | refused by code, never by asking the model again |
| Rules and model make the same mistake | the closed set shows how often; the proof on screen and disk stays |
| The free key is used up | the rules alone, as today |
| It gets slower | 2 seconds at most, and the rules read at the same time. Measured, not promised |
| The sentence goes to a cloud service | only with a key the owner entered, never in privacy mode |

## What is needed from the owner

1. A working AI key, for step 2. Groq has a free one.
2. Twenty or more larger tasks they would really say, in their own words. Made-up sentences are all written by the same hand, and that is the weakest point of every number above.
3. About an hour at the laptop for step 6.
