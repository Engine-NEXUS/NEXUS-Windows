import { describe, expect, it } from "vitest";
import { badgePositions } from "./numberBadgesModel";

describe("number badges", () => {
  it("draws at CSS pixels on a scaled screen", () => {
    expect(badgePositions([{ n: 1, x: 300, y: 150 }], 1.5)).toEqual([{ n: 1, left: 200, top: 100 }]);
  });
  it("leaves out a badge without a place", () => {
    expect(badgePositions([{ n: 1, x: NaN, y: 1 }, { n: 2, x: 4, y: 6 }], 1)).toEqual([{ n: 2, left: 4, top: 6 }]);
  });
});
