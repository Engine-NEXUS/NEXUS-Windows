import { describe, expect, it } from "vitest";
import { captionPlace, placeMarks, type Mark } from "./screenMarksModel";

const mark = (id: number, over: Partial<Mark> = {}): Mark => ({ id, x: 300, y: 150, w: 90, h: 30, style: "ring", label: "Save", ...over });

describe("placeMarks", () => {
  it("counts in page pixels at 150 % scaling", () => {
    expect(placeMarks([mark(1)], 1.5)[0].rect).toEqual({ x: 200, y: 100, w: 60, h: 20 });
  });
  it("keeps a tiny control visible, around the same middle", () => {
    expect(placeMarks([mark(1, { x: 100, y: 100, w: 4, h: 4 })], 1)[0].rect).toEqual({ x: 94, y: 94, w: 16, h: 16 });
  });
  it("writes the same name once and drops broken boxes", () => {
    const out = placeMarks([mark(1), mark(2), mark(3, { label: "Print" }), mark(4, { w: 0 }), mark(5, { x: NaN })], 1);
    expect(out.map((m) => m.label)).toEqual(["Save", "", "Print"]);
  });
});

describe("captionPlace", () => {
  const screen = { w: 1000, h: 600 };
  const label = { w: 100, h: 24 };
  it("is under the box, in the middle", () => {
    expect(captionPlace({ x: 400, y: 100, w: 60, h: 20 }, label, screen)).toEqual({ left: 380, top: 134 });
  });
  it("is above the box near the bottom", () => {
    expect(captionPlace({ x: 400, y: 570, w: 60, h: 20 }, label, screen).top).toBe(532);
  });
  it("never leaves the screen", () => {
    expect(captionPlace({ x: 0, y: 0, w: 20, h: 20 }, label, screen).left).toBe(8);
    expect(captionPlace({ x: 985, y: 0, w: 15, h: 20 }, label, screen).left).toBe(892);
  });
});
