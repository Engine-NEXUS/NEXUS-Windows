# 328: The whole code, part by part

Date: 2027-01-02. Goal of the owner: every part of NEXUS gets clean code, one part after the other, and a part is tested before the
next one starts. It follows [325](../changes/325-code-that-stood-in-two-places.md), 326 and 327, which went through all files once.

`node scripts/code-parts.mjs` gives every source file to exactly one part and fails when a file belongs to none. With a number it
lists the files and long functions of that part. At the start:

| Part | Files | Lines | Functions over 100 lines | Copied lines | No result |
|---|---:|---:|---:|---:|---:|
| 1. GitHub, projects and reviews | 25 | 15797 | 14 | 48 | 57 |
| 2. Cloud answers and keys | 32 | 13446 | 12 | 16 | 80 |
| 3. Speaking, sound and music | 27 | 9934 | 3 | 34 | 66 |
| 4. Programs, power and Windows | 49 | 20077 | 12 | 57 | 88 |
| 5. Memory, mail, calendar and messages | 79 | 31113 | 13 | 118 | 122 |
| 6. Coding agents | 31 | 13792 | 9 | 9 | 39 |
| 7. Screen understanding | 13 | 6501 | 2 | 43 | 12 |
| 8. Desktop control and larger tasks | 71 | 34637 | 29 | 9 | 122 |
| 9. Understanding sentences | 27 | 17228 | 23 | 133 | 14 |
| 10. Turn, start and windows | 20 | 22609 | 26 | 70 | 179 |
| 11. Microphone, wake word and speech to text | 33 | 17497 | 14 | 134 | 56 |
| 12. Command Hub (waits for the owner) | 48 | 12935 | 23 | 181 | 0 |
| 13. Screens | 223 | 37190 | 51 | 283 | 0 |
| 14. Worker, Python helpers and scripts | 265 | 63348 | 28 | 164 | 23 |
| All | 943 | 316104 | 259 | 1299 | 858 |

## What happens in each part

1. Read every function of the part. Is it needed? Does something else already do it? Can it be said in fewer lines?
2. Delete, merge, shorten. Split functions over 100 lines by subject. Look at every thrown-away result: a failure the owner should know
   about is said or logged.
3. Compare old and new behaviour on many inputs where the code allows it. Keep the comparison as a test when it is worth keeping.
4. All tests, the type-check for Windows and every check of GitHub. Then one commit with its note, and the table below.
5. Only when GitHub is green for that commit, the next part.

What can only be proven on a Windows desktop or with a microphone is written down as not tested.

## Order

Parts 1 to 7 first: they are well covered by tests, and no open work touches them. 8 and 9 when pull requests 135 and 139 are merged,
because they change the same files. 10 after them. 11 last, because only a microphone proves it.

**12 waits.** The owner is changing the Command Hub in another session. Nobody touches `frontend/src/settings-sidebar` and
`frontend/src/settings` until the owner says that work is merged. Then these are waiting there:

- In the full window (tray: "Command Hub (Full Window)") the Close button and Escape close the side panel instead of the window.
  `hide_settings_sidebar` has to close the window that asked.
- `settings/SettingsApp.tsx` (1,236 lines) and half of `settings.css` are an old page nobody can open. With it go the commands
  `close_settings_window` and `get_voice_sync_state`. Two buttons exist only there and belong in the Hub: "delete stored
  conversations" (`clear_transcript`) and "run setup again" (`open_setup_window`).
- The phone preview in `hub/AppearancePage.tsx` is written out twice.

## Found on the way, not solved yet

- Part 13 and 7: `net/screenTour.ts` is never started, although note 85 says so. It would hide the orb while a screen tour is being
  prepared and close it when a tour is cancelled. The orb has changed since. Decide with a live run: start it or delete it.

## Progress

| Part | State | Note |
|---|---|---|
| all files once | copies shared, GitHub commands as a table, unused code deleted | 325, 326, 327 |
