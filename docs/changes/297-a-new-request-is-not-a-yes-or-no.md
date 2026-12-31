# 297: A new request is not taken for a yes or no

Status 2026-12-28: built, tested and run live in the separate test copy; in the daily copy since 18:18 (build `1d11a95a64a8af4a`). Nothing committed.

## What was wrong

After a start NEXUS may ask whether to reopen everything. The first sentence after it was often answered with "Sorry sir, was that a yes or a
no?", also when it was a clear request ("remember my shelf number is 7"). The same happened with every other open question. The old rule took
50 of 62 ordinary requests for an unclear answer.

## What changed

`unmatched::is_unclear_answer` asks NEXUS's own parsers first: a sentence that any of them understands, or that begins like a question or an
order, is a request. Only what is left ("mm", "dirt") is asked again, once. The two old rules in `intent_parser.rs` are gone.

## Tested

- 62 requests and 24 unclear answers, written down before the rule (`src-tauri/tests/fixtures/open_question.tsv`): all right. Of 1,209 sentences
  from the feature list 2 are still asked again, both small talk.
- Live, with "Forget your shelf number for good, sir?" open: remember something, the time, a GitHub list and a timer were carried out at once
  (4 of 4); a "yes" afterwards did nothing. "Hmm" and "mm" were asked again, and the "yes" or "no" after that counted.

## Not tested

- The opening question itself: the test copy did not ask it in these starts. It takes the same path as the question above.
- The owner's own voice.
