# 324: The command parser is a table

Date: 2027-01-02. Step 3 of [plan 323](../features/323-production-ready-plan.md), first file: `src-tauri/src/intent_parser.rs`.

## What was wrong

- `parse_deterministic_inner` was a chain of 594 lines. Most of it was the same three lines, 45 times.
- `parse_github_sentence` had 720 lines. The same block of 8 to 15 lines was written out about 40 times. Parts could never run: a
  repository was searched in sentences whose pattern had already ruled one out.
- The same GitHub dashboard check stood in the chain twice.

## What changed

- The chain is two ordered lists, `FIRST_PARSERS` and `LATER_PARSERS`. The first parser that recognises a sentence wins, as before. A
  new command is one line in the list. The notes on why something comes before something else are kept.
- The GitHub sentences are five short functions: one pull request, the list, changes, people, repositories.
- `ParseResult::sure` and `ParseResult::scored` replace the block that was written out each time.
- The file is about 640 lines shorter. 14 functions over 300 lines are left, from 16.

One answer is different, on purpose: "list pr files for pr 23" took "pr 23" as the name of the repository and would have asked GitHub
for it. Without a repository it is now not a command, as "merge pr 23" never was.

## Tested

- Old and new parser side by side on 55,745 sentences: every quoted sentence in the code, the documents and the language data, and
  18,213 generated GitHub sentences. 17,991 were commands. The only 9 differences were the case above.
- All Rust tests on Linux: 4,738 passed, 0 failed, 68 ignored as before.

## Not tested

- On Linux no browser is open, so "show the prs" with a repository open in the browser was compared by reading only.
- Nothing was spoken to it on Windows.
