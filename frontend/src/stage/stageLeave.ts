/**
 * How things leave the stage when the orb is closed.
 *
 * The owner closed the orb with the talk key and it "disappeared in thin air" (2026-12-27): the pouch does pull back
 * to the screen edge, but the whole frame faded out over the same 300 ms, and the captions were removed in one frame.
 */

/** The pouch pulls back to the screen edge in this time. */
export const PEBBLE_EXIT_MS = 420;
/** The frame stays solid while the pouch pulls back and only fades at the very end. */
const EXIT_FADE_MS = 60;
/** A caption that is closed moves up and fades in this time (ghost.css `.stage-leaving`). */
export const CAPTION_LEAVE_MS = 260;

/** The orb frame's opacity transition. */
export function orbFade(shown: boolean): string {
  return shown ? "opacity 0.3s ease" : `opacity ${EXIT_FADE_MS}ms linear ${PEBBLE_EXIT_MS - EXIT_FADE_MS}ms`;
}

/** How far the pouch still hangs down, 1 to 0: it starts slowly and speeds up, like paper being pulled back in. */
export function pebbleExitStretch(elapsedMs: number): number {
  const t = Math.min(1, Math.max(0, elapsedMs / PEBBLE_EXIT_MS));
  return 1 - t * t;
}

/**
 * Does the microphone caption leave with the orb? Only when it was on screen and the orb was closed. Not when an
 * answer takes its place (that caption uses the same spot) and not between the listening dots and the first words.
 */
export function pillLeaves(p: { wasShown: boolean; shown: boolean; replying: boolean; closed: boolean }): boolean {
  return p.wasShown && !p.shown && !p.replying && p.closed;
}

/** Does the answer caption need the leaving movement? A line that ended by itself has already faded. */
export function answerLeaves(lastPhase: string | undefined, nextPhase: string | undefined): boolean {
  return lastPhase === "active" && (nextPhase === undefined || nextPhase === "cleared");
}
