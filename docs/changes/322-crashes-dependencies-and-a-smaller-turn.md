# 322: A crash ends one turn, dependencies are current, and the turn function is split

Date: 2027-01-02. From a review of the whole project (plan: [323](../features/323-production-ready-plan.md)).

## Stability: a crash no longer ends NEXUS

**Was wrong:** `panic = "abort"` in the release build. Every place that catches a crash (reading a PDF, the click areas of the
stage, the early hello) did nothing in the shipped app: one bad file closed NEXUS.

- Release builds now unwind, so those places work.
- A crash inside a turn is caught in `orchestrator.rs`. NEXUS says "Something broke inside me on that one, sir. I can't say
  whether it was done." and the next turn works.
- A crash while a recording is handled ends that recording as "not understood". Before, NEXUS would have stayed deaf.
- 148 shared locks used `.lock().unwrap()`: after one crash while such a lock was held, every later use would crash too. They
  now go on.
- `scripts/check-panic-safety.mjs` keeps both from coming back.

Not covered: a crash in a Windows callback (`extern "system"`) still ends the app, and a crash in another background thread ends
that thread only, with a line in the log.

## Security

- **Dependencies.** 28 known problems in the Rust packages and 23 in the npm packages; now none in what is built. Four remain in
  `Cargo.lock` for `zbus` 4.4 and `zvariant` 4.2, which no build compiles (`src-tauri/.cargo/audit.toml` says why). Two "unsound"
  notes stay, `glib` and `tao`, both Linux only; they need a newer Tauri.
- Larger jumps: rusqlite 0.40 to 0.44, circular-buffer 1 to 2, Vite 5 to 8, Vitest to 5, Wrangler 3 to 4.
- `dependency-audit.yml` checks every week and whenever a lock file changes.
- **Worker deploys** now wait for the type check, the tests and a trial bundle. Before, a push to `main` went live while its
  tests were still running.
- **Sign-in tokens** (Google, GitHub, Swiggy) are encrypted in the Worker's database (`token_vault.ts`) once the secret
  `NEXUS_TOKEN_KEY` is set. Without it everything works as before, unencrypted. Old rows stay readable and are encrypted at
  their next refresh.
- **No code from outside.** The stage loaded program code from `cdn.jsdelivr.net` at every start. That is gone, and the page
  policy now forbids foreign scripts, inline scripts and `eval`.

## Less code, same behaviour

- The old microphone path in the browser is deleted (`audio/vad.ts`, most of `audio/recorder.ts`, two packages, a model of
  2.3 MB). Rust has recorded for months and nothing called it. One piece still ran: after the first setup the screen opened the
  microphone a second time and never closed it.
- A spoken parameter ("play ... on Spotify") was recorded once; the second time the microphone was muted and nothing was heard.
  It is now closed and opened again.
- `process_transcript_inner` had 2,804 lines and now has 1,013. Its parts (local command, Worker, GitHub, connected services,
  Ghost session, screen control) are functions of their own. The code was moved, not rewritten.
- Three copies of "give me a valid token" in the Worker are one.
- `scripts/check-function-size.mjs`: functions over 300 lines may only shrink; 16 are left.

| Loaded when the stage window opens | Before | After |
|---|---:|---:|
| From the program itself | 3.57 MB | 0.64 MB |
| From outside | 2 files | none |

Measured in Chromium on Linux with the built pages, not in WebView2.

## Found and repaired on the way

- rusqlite's new `serialize` needs the connection for itself, so the memory is copied first. The copy reports "busy" as a
  success; written to disk, that would have replaced the memory with half a file. Only a complete copy is written now (test:
  `an_image_is_complete_or_nothing`).
- The test server of `site_probe` answered before it had read the request. The newer tokio made that visible. Only the test
  was wrong.
- `bake-early-orb.mjs` used a package that only came along with the old Vite. It uses Vite now; the frames are the same, byte
  for byte.

## Tested

On Linux:

| Suite | Result |
|---|---|
| Rust, library and integration | 4,737 passed, 0 failed, 68 ignored as before |
| Frontend | 1,491 passed |
| Worker | 149 passed (4 new for the token encryption) |
| Agent watch and desktop control harnesses | 135 and 164 passed |
| Python (agent, memory, voice tools, trials) | 102 passed |
| Gates of `ci-local.mjs` | all pass, except the dead-code ratchet: its list is for Windows and can only be judged there |


- All nine windows opened in Chromium under the new page policy: no blocked script. The hand model loads under it too.
- `wrangler deploy --dry-run` with the new Wrangler. Nothing was deployed.

On GitHub's Windows machine (run 53304831555): 4,744 library tests passed, both installers were built with the release profile, and
the silent install and uninstall passed 35 of 35 checks. The installer grew from 98.5 to 100.2 MB (MSI: 117.7 to 121.2 MB).

## Not tested live

- **Nothing ran on Windows by hand or with a microphone.** A forced crash on the laptop is still to do.
- The Worker with a real `NEXUS_TOKEN_KEY` and real accounts.
- Signing in again, the memory file of a real user with the new database version, and "play ... on Spotify" twice.
