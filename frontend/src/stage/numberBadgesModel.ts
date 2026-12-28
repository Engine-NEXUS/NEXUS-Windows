/** The middle of a badge in physical pixels, as Rust measured it. */
export interface Badge {
  n: number;
  x: number;
  y: number;
}

/** Where to draw them on the page, which counts in CSS pixels. */
export function badgePositions(badges: Badge[], scale: number): { n: number; left: number; top: number }[] {
  return badges
    .filter((b) => Number.isFinite(b.x) && Number.isFinite(b.y))
    .map((b) => ({ n: b.n, left: b.x / scale, top: b.y / scale }));
}
