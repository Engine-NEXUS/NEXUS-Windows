# 327: Unused code deleted

Date: 2027-01-02. Code quality, step 3 of 3 ([plan 323](../features/323-production-ready-plan.md)).

## What was wrong

128 functions, types and fields in the Rust code were written but never used, and about 70 in the frontend. The check for unused code
only stopped new ones. Most belonged to features that were planned and never connected, each with its own tests, so they looked alive.

## What changed

- Deleted from Rust, with the tests that tested nothing else: Google Photos, the first Google centre and its alerts, Gmail receipts and
  drafts, calendar overlap checks, map links, the list of symbols in a repository, the spoken repeat-back texts of four centres, the old
  end-of-speech rule, the old wake word text check, double-click and drag by mouse, the Worker as an answer service of the router.
- One entry is left of 128: a field that only a test reads. The Worker session commands `cancel_session` and `close_session`, which
  nobody called, went as well.
- 13 small helpers that only tests use are now compiled for tests only.
- Frontend: what nobody imports is deleted or no longer exported. The Command Hub is left out, the owner is working on it.

Everything is still in the git history.

## Tested

- All Rust tests: 4,689 passed, 0 failed, 68 ignored as before. Afterwards only the two session commands were removed; for that the
  type-check for Linux and Windows and the 17 network tests ran again.
- The separate test builds: 139, 43 and 168 passed. Frontend: 1,491 passed, build fine. Every check of GitHub that needs no Windows.

## Not tested

- Nothing was run on a real Windows desktop.
