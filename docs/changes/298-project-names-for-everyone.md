# 298: Project names for everyone

Status 2026-12-28: built, tested and run live in the separate test copy; in the daily copy since 18:18 (build `1d11a95a64a8af4a`). Nothing committed.

NEXUS is open source, so GitHub commands must work for any user's projects, not only the owner's. The owner asked for Indian names first, then
the rest of the world. Two cloud sessions tested change 296 with 100 and 300 projects; their finds are included.

## What was wrong

- Five names of the owner's projects were built into the code, and "service" always became servx, "sync" always zync, for every user.
- Small slips picked the wrong project: "sample 4" found sample5, "calculator app" found calculator, "comment on pr 5 in react rooter" went to react.
- "I found aws under aws, aws, and aws, sir. Which one?" named owners only, and no answer to it was understood.
- Projects after number 300 (200 in an organisation) were missing, and NEXUS did not say so. "Find PR 7" looked at 60 projects and then said there
  was none.
- After a start the names were unknown until the first GitHub command.
- "List prs in docs" listed the Documents folder. "Find pr 7" searched the web.

## What changed

- **One lookup** (`repo_names.rs`), only against the user's own list: capitals, dashes, dots, accents, "dash" and "dot" said aloud, numbers as words,
  names with small words in them, the beginning of a name, a few wrong letters, and last the sound ("rohan dikshit" for Rohan_Dixit). A number
  must always be the same. When two fit equally, NEXUS asks.
- **"Which one?" can be answered** with a number, a name or an owner: "4 projects fit nexus, sir: nexus-admin, NEXUS-Windows, ... Which one?" "The second
  one." Commands that change something still ask for a yes afterwards.
- **All projects are read**, page by page. If GitHub fails halfway, the old list stays. The list is kept on the laptop (`github_projects.json`) and read
  again 25 s after a start; `orchestrator_github_clear_token` deletes it.
- **"Find PR 7"** checks the 200 busiest projects and says how many it did not check.
- **The command heard wrong** is mended when the rest names one of the user's projects: "marj poll request 5 in ...", "least open piers in ...", "list
  branches and ...". Merge, approve, close and comment still ask first.

GitHub itself allows only a-z, digits, "-", "_" and "." in a project name. Of 77,780 fetched names none had another letter: Japanese, Chinese, Russian or
Hindi names arrive in Latin letters.

## Measured: from text

77,780 public names from eight regions (28,078 of them from India), owners with 300 projects each, ten commands. Only names were read from GitHub.

| How it is said | Before | Now |
|---|---:|---:|
| The words of the name | 92.0 % | 99.9 % |
| "the ... repo" | 82.8 % | 99.9 % |
| One glued word | 99.9 % | 100 % |
| One wrong letter | 82.9 % | 99.4 % |
| "dash" said aloud | not measured | 99.8 % |
| A number as a word | not measured | 99.4 % |
| Only the first two words | not comparable | 93.9 %, and 5.7 % rightly asked |
| A project of somebody else's | not measured | 93.5 % nothing or not found, 2.7 % a wrong project |

Before: 33,592 sentences. Now: 15,192, with harder cases added. By region now: India 98.6, Japan 98.6, China 98.6, Russia 98.4, Arab countries, Iran and Turkey
98.2, Europe 98.2, Africa and Latin America 97.7, Korea 97.1 %.

## Measured: from sound

144 sentences with nine English accents (India, Singapore, Hong Kong, Nigeria, Kenya, Philippines, Britain, Ireland, USA; computer voices), through the
speech engine NEXUS uses on the laptop.

| Clips | Before the sound and mending rules | Now |
|---|---:|---:|
| First 82, used to find the rules | 52 (63 %) | 71 (87 %) |
| 62 kept aside, first try | not measured | 49 (79 %) |
| The same 62 after two more general rules | | 54 (87 %) |
| India, all 60 | | 54 (90 %) |

**79 % is the honest figure for new names.** Mostly the command word was heard wrong, not the name. What is left are names the engine turns into other
words ("ring" for rain, "Cali" for Charly).

Teaching the engine the user's project names was tried and left out: 49 instead of 52 of 82 right.

## Tested

- All 4,517 Rust tests. A small GitHub of its own with 1,250 projects and an organisation with 777: all read; an error on page 2 keeps the old list.
- Local CI: the same 7 of 45 checks fail as before these changes (packages missing on this laptop).
- Live in the test copy, with the owner's real 134 projects, reading only: "the second one", "nexus papers", "no" and an unclear "hmm" after "Which one?", also for "analyse nexus";
  four commands heard wrong; "find pr 99999"; an unknown name was refused; two questions (approve, close, pull request 99999) were cancelled by a
  recorded "no".

## Not tested

- A person's own voice, and a user with more than 134 real projects.
- A "yes" to a command that changes GitHub.

## Known limits

- In a comment, an unknown project name can still be taken for a known one that begins the same (2.7 % above, nearly all of them comments). The question
  reads the project and the text aloud first.
- "List branches" reads up to 30 branch names aloud, 22 seconds in the live run. Not changed here.
