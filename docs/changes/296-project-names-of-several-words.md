# 296: Project names of several words in GitHub commands

Status 2026-12-28: built, tested and run live in the separate test copy; in the daily copy since 13:31 (build `53c5f068ce16a278`). Nothing committed.

## What was wrong

"Approve pull request 5 in nexus win" was not understood. The sentence patterns took a project name of one word only, in every GitHub
command (merge, approve, close, show, list, branches, releases, workflows, collaborators, organisations).

"Update branch for pr 5 in zync" was never understood, not even with one word.

## What changed

- A name said in several words is joined before the patterns see it ("nexus win" becomes "nexus-win"), in one place:
  `join_project_name` in `intent_parser.rs`. "In the nexus win repo" works too. The lookup that was already there ignores the dash and
  finds NEXUS-Windows.
- Only in sentences about pull requests, branches, releases, workflows, collaborators or organisations. "Remove milk from my shopping
  list" stays what it was.
- In "comment on pr 5 in nexus win looks good to me" the owner's own project list says where the name ends.
- "Update branch for pr 5 in ..." is understood.

## Tested

- 30 GitHub sentences and 7 that must not change; Rust tests of the touched parts (2,449).
- Live in the test copy, with pull request number 99999, which does not exist: approve, close, comment, update branch and run a workflow
  again found NEXUS-Windows or NEXUS-PAPERS and asked first. "List branches" and "list open prs" answered. An unknown name ("purple
  banana") was refused. A spoken "no" (a recorded voice) cancelled the approval.

This also closes a gap of change 295: its GitHub questions have now been seen live.

## Not tested

- A "yes" to one of these questions: it would change something on GitHub.
- The owner's own voice saying these names.
- In a comment, a name the project list does not know yet: then only its first word is taken, as before. The question reads both aloud.
