# 297: A spoken comment waits for a yes

2026-12-28. "Comment on PR 5 in react rooter looks good to me" posted at once. With many projects a small slip in the
name can pick another real project, so the comment could land in the wrong place, under the owner's name.

**Changed** (`src-tauri/src/github_cmd.rs`): every spoken comment is now read back and waits: "Shall I comment "looks good to
me" on PR #5 in owner/repo? Say yes to confirm." It uses the same question, panel and "yes" / "cancel" as merge and close.
The owner decided this on 2026-12-28.

**Tested:** a unit test checks that the command stops and returns the question with the full project name and the text.

**Not tested live:** the panel and the spoken "yes" on Windows, and a real comment on GitHub.

**Not changed:** approve, update branch and create release still run without a question.

**Merged 2026-12-31:** the integration branch had already made a spoken comment ask first (`needs_yes::github`, with the
text read back, test `test_comment_pr_asks_first`). The merge kept that code; this record stays for its reasoning.
