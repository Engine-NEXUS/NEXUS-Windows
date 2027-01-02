# 323: NEXUS ready for other people (2027-01-02)

Goal of the owner: every area at 8 or above, working first on product readiness, maintainability, stability, efficiency and
security, then on code quality. Scores are from the review of 2027-01-02, out of 10. They are an opinion, not a measurement:
the last column says what has to be true before one goes up.

| Area | Score | 8 when |
|---|---:|---|
| Testing and CI | 8.5 | reached |
| Documentation | 8.5 | reached |
| Code quality | 6.5 | no function over 300 lines (10 left); copies merged and unused code deleted (325 to 327); the parts of [328](328-code-quality-part-by-part.md) done |
| Security | 6.5 | no known problem in a shipped package, tokens encrypted in the live database, history cleaned or keys replaced, installer signed |
| Efficiency | 6 | memory and start time measured on the laptop, a limit written down and checked in each release |
| Stability | 5.5 | a forced crash on the laptop ends one turn only; one week of daily use without a restart |
| Maintainability | 5.5 | `orchestrator.rs`, `wakeword_oww.rs`, `lib.rs` and `intent_parser.rs` split by subject |
| Product readiness | 5 | a stranger installs it on a clean Windows PC and gives the first command within 10 minutes; features at 4 stars after live runs |

## What was missing

Looked for what a released app has and NEXUS does not:

1. **No updates.** There is no updater in the app. The only release is v0.1.0 of 2026-08-31, so nobody outside gets any fix.
2. **The installer is not signed.** Windows warns about an unknown publisher at the first start.
3. **No licence file** in a public repository. Nobody knows what they may do with the code.
4. **Nobody watched the dependencies.** Done in 322: a check every week and at every change.
5. **A crash took everything down**, and nobody hears about it. The first half is done in 322. A crash is still only a line in
   the log.
6. **Anything can go to `main`.** The branch is not protected: 42 of the last 100 test runs there were not green.
7. **GitHub's secret scanning is off**, in a repository that once had a key in it.
8. **Live proof.** Most features have automated tests only, which caps them at 3 stars.

## Order

| Step | What | Who |
|---|---|---|
| 1 | Crashes, dependencies, checked Worker deploys, old microphone code removed, tokens encrypted (322) | done |
| 2 | Set `NEXUS_TOKEN_KEY` on the Worker; turn on secret scanning and branch protection; choose a licence | owner |
| 3 | Split the remaining long functions, one file at a time, without a change in behaviour: `intent_parser.rs` (done, 324), then the rest of `orchestrator.rs`, `lib.rs::run`, and `wakeword_oww.rs` last, because only a microphone proves it | code |
| 4 | After a crash: say so at the next start and offer the log. Nothing is sent without a yes | code |
| 5 | Updater: check, show what is new, install after a yes. The release workflow already has places for the signing keys | code, owner for the keys |
| 6 | Memory and start time on the laptop: idle, listening, one hour of use. Write the limit down | owner's laptop |
| 7 | Clean Windows PC: install, first command, remove | Windows test machine |
| 8 | The live list of [271](271-every-area-to-four-stars-plan.md) | owner's laptop |
| 9 | Signing certificate for the installer (costs money every year) | owner |

Steps 3 and 4 need nobody. Product readiness and efficiency cannot reach 8 by writing code: they need steps 5 to 8.

## Rules while splitting

- Move code unchanged first and let the compiler check it. Improve it in a second commit.
- The size list (`scripts/baselines/long-functions.txt`) may only shrink.
- One file at a time, and not while an open pull request changes the same part.
