import type { DrawStyle } from "./annotations/drawKit";
import type { Rect, Size } from "./tourGeometry";

/** A mark as Rust measured it (`screen_point.rs`), in physical pixels. */
export interface Mark {
  id: number;
  x: number;
  y: number;
  w: number;
  h: number;
  style: DrawStyle;
  label?: string;
}

export interface PlacedMark {
  id: number;
  style: DrawStyle;
  rect: Rect;
  /** Empty for the second and later marks with the same name: eight times "Reply" would hide the page. */
  label: string;
}

const LEAST = 16;

/** Where to draw the marks on the page, which counts in CSS pixels. */
export function placeMarks(marks: Mark[], scale: number): PlacedMark[] {
  const named = new Set<string>();
  return marks
    .filter((m) => [m.x, m.y, m.w, m.h].every(Number.isFinite) && m.w > 0 && m.h > 0)
    .map((m) => {
      const w = Math.max(LEAST, m.w / scale);
      const h = Math.max(LEAST, m.h / scale);
      const label = m.label && !named.has(m.label) ? m.label : "";
      if (m.label) named.add(m.label);
      const rect = { x: (m.x + m.w / 2) / scale - w / 2, y: (m.y + m.h / 2) / scale - h / 2, w, h };
      return { id: m.id, style: m.style, rect, label };
    });
}

const inside = (value: number, max: number) => Math.max(8, Math.min(value, max - 8));

/**
 * The left top corner of a mark's name: under the box, or above it near the bottom of the screen.
 * From Opensky `app/overlay.js` (`placeCaption`), MIT, Copyright (c) 2026 Saad Kamal and Opensky contributors.
 */
export function captionPlace(box: Rect, label: Size, screen: Size): { left: number; top: number } {
  const gap = 14;
  const under = box.y + box.h + gap;
  const top = under + label.h <= screen.h - 8 ? under : box.y - gap - label.h;
  return { left: inside(box.x + (box.w - label.w) / 2, screen.w - label.w), top: inside(top, screen.h - label.h) };
}
