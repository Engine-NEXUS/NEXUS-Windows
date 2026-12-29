/** One of the four cursors as `hands_run.rs` sends it, in physical pixels. */
export interface Hand {
  n: number;
  x: number;
  y: number;
  /** Its button is not there yet: it waits beside the window. */
  waits: boolean;
}
export interface HandsEvent {
  cursors?: Hand[];
  rings?: Hand[];
}
export interface Drawn {
  n: number;
  left: number;
  top: number;
  waits: boolean;
  /** On its way back into the orb. */
  home: boolean;
}
export interface Ring {
  id: number;
  n: number;
  left: number;
  top: number;
}

/** How long a cursor flies, and how long a ring shows. The presses never wait for either. */
export const FLY_MS = 220;
export const RING_MS = 450;
/** No plan is silent for so long; the message that ends it was lost. */
export const LOST_MS = 45_000;

const usable = (h: Hand) => h.n >= 1 && h.n <= 4 && Number.isFinite(h.x) && Number.isFinite(h.y);

/** The cursors after an event. One that is no longer in it flies home. */
export function nextHands(before: Drawn[], event: HandsEvent, scale: number, orb: { left: number; top: number }): Drawn[] {
  const now = (event.cursors ?? []).filter(usable).map((h) => ({ n: h.n, left: h.x / scale, top: h.y / scale, waits: h.waits, home: false }));
  const gone = before.filter((b) => !now.some((h) => h.n === b.n)).map((b) => ({ ...b, ...orb, waits: false, home: true }));
  return [...now, ...gone].sort((a, b) => a.n - b.n);
}

/** Those that arrived in the orb are taken away. */
export const withoutHome = (hands: Drawn[]) => hands.filter((h) => !h.home);

/** A ring where a press happened, also for one that was too quick to see the cursor. */
export function newRings(event: HandsEvent, scale: number, nextId: number): Ring[] {
  return (event.rings ?? []).filter(usable).map((r, i) => ({ id: nextId + i, n: r.n, left: r.x / scale, top: r.y / scale }));
}
