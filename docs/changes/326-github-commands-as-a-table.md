# 326: GitHub commands are a table

Date: 2027-01-02. Code quality, step 2 of 3 ([plan 323](../features/323-production-ready-plan.md)).

## What was wrong

- `github_cmd.rs` wrote the same block for every command: build the address, send, look at the status, say it.
- GitHub answers a successful delete with an empty reply. NEXUS could not read that as JSON and said "Error trying to ..." although it
  was done. This hit five commands: remove a collaborator, remove a member, make a member an outside collaborator, delete a branch,
  delete a release.

## What changed

- One line per command says what is asked (`Call`), and one function sends it. The five commands now say that it is done.

## Tested

- The old and the new file against a small local server: 37 commands, each when it works, when there is nothing to list, when GitHub
  says "not found" and when it refuses the key, and merging also with a conflict. 150 cases. All requests are the same. All replies are
  the same, except the five commands above, which no longer report an error for work that was done.
- `github_cmd_wire_test.rs` keeps that comparison: a changed request or reply fails the test.

## Not tested

- No command was sent to the real GitHub.
