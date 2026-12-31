import { describe, expect, it } from "vitest";
import { newRings, nextHands, withoutHome, type Hand } from "./handCursorsModel";

const hand = (n: number, x: number, y: number, waits = false): Hand => ({ n, x, y, waits });
const orb = { left: 500, top: 20 };

describe("the four cursors", () => {
  it("stand on their targets, in CSS pixels, in the order of their numbers", () => {
    const got = nextHands([], { cursors: [hand(2, 300, 150), hand(1, 30, 60, true)] }, 1.5, orb);
    expect(got).toEqual([
      { n: 1, left: 20, top: 40, waits: true, home: false },
      { n: 2, left: 200, top: 100, waits: false, home: false },
    ]);
  });
  it("fly back into the orb when their work is done, and are gone after that", () => {
    const two = nextHands([], { cursors: [hand(1, 10, 10), hand(2, 20, 20)] }, 1, orb);
    const one = nextHands(two, { cursors: [hand(1, 10, 10)] }, 1, orb);
    expect(one[1]).toEqual({ n: 2, ...orb, waits: false, home: true });
    expect(withoutHome(one).map((h) => h.n)).toEqual([1]);
  });
  it("a cursor that is needed again on its way home turns round", () => {
    const home = nextHands([{ n: 3, left: 1, top: 1, waits: false, home: false }], {}, 1, orb);
    expect(nextHands(home, { cursors: [hand(3, 8, 9)] }, 1, orb)).toEqual([{ n: 3, left: 8, top: 9, waits: false, home: false }]);
  });
  it("an empty message sends all of them home", () => {
    const four = nextHands([], { cursors: [1, 2, 3, 4].map((n) => hand(n, n, n)) }, 1, orb);
    expect(nextHands(four, { cursors: [], rings: [] }, 1, orb).every((h) => h.home)).toBe(true);
  });
  it("nothing is drawn for a fifth cursor or one without a place", () => {
    expect(nextHands([], { cursors: [hand(5, 1, 1), hand(1, NaN, 1)] }, 1, orb)).toEqual([]);
  });
  it("a press shows a ring, also when its cursor is already gone", () => {
    expect(newRings({ cursors: [], rings: [hand(4, 90, 30)] }, 1.5, 7)).toEqual([{ id: 7, n: 4, left: 60, top: 20 }]);
  });
});
