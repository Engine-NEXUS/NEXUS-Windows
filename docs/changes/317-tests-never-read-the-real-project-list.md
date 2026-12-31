# 317: Tests never read the real project list, and "the pr of" a new project is understood

Date: 2026-12-31. Branch `claude/festive-cannon-5dv5qz`, on `main` (ccd23993), which already has change 315.

## What was wrong

- Two tests in `src-tauri/tests/test_user_commands.rs` needed "zync" in the user's own GitHub project list. Change 315
  repaired them by pointing `APPDATA` to a temporary folder. That does not work with the `contributor` feature: it uses
  `dirs_next::data_dir()`, which on Windows asks Windows itself, so no environment variable moves it.
- `e2e_voice_fixture.rs`, `flow_probe.rs` and `phrasing_probe.rs` call the same parser and still read the real list.
  `offline_commands.rs` calls it too; its sentences happen not to reach the list.
- "Analyse the pr of zync" was read as "analyse the repository *pr of zync*" whenever the name was not in the list: right
  after a first start, for a new project, and for a slightly misheard name.

## What changed

- `intent_parser::use_made_up_projects(names)` puts a list in memory; the file is then not read, with any feature and on
  any system. Only `tests/common/mod.rs` calls it, and all five test programs call the parser through that file. The
  temporary folder of change 315 is gone.
- After "the pr of", one word that can be a project name (or `owner/name`) now means that project's open pull requests,
  as it already did after "in". A name one or two letters off is corrected, also as after "in". GitHub is asked, and
  NEXUS says so when there is no such project.
- Kept narrow: "of mine", "of today", "of the company" and other groups of words are read as before. "Of ravi in servx" is
  still a person. "Of ravi" alone now looks for a project called ravi; before, it looked for one called "pr of ravi".

`larger_tasks` and `phase2_integration` do not call the parser.

## Tested

On Linux, in the cloud:

| Check | Result |
|---|---|
| `cargo test --tests --features custom-protocol,admin-brain -- --test-threads=1`, empty data folder | 4,698 passed, 0 failed, 66 left out (59 in the library, 7 in the other programs) |
| Which files the test programs open (`strace`), with a list named "decoy" in the user's folder | never opened |
| The same with the feature `contributor` | never opened; all 21 tests of the four programs that run pass |
| Counter-check: the made-up list switched off, both features | three of the four programs open the user's list, and one test of `test_user_commands` fails |
| New test `the_pr_of_an_unknown_project_is_still_about_a_pull_request` | passes |
| Unused-code list | nothing from this change (on Linux it is red anyway, as in change 315) |

## Not tested

- Nothing on Windows, and nothing live or by voice.
- "Analyse the pr of zync **repo**" (with "repo" at the end) is still read as a repository called "pr of zync". Seen in the
  code, not changed.
