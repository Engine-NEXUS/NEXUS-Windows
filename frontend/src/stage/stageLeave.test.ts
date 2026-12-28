import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { answerLeaves, CAPTION_LEAVE_MS, orbFade, PEBBLE_EXIT_MS, pebbleExitStretch, pillLeaves } from "./stageLeave";

describe("closing the orb", () => {
  it("stays solid until the pouch is almost back at the screen edge", () => {
    const [, dur, delay] = /opacity (\d+)ms linear (\d+)ms/.exec(orbFade(false))!.map(Number);
    expect(dur + delay).toBe(PEBBLE_EXIT_MS);
    expect(pebbleExitStretch(delay)).toBeLessThan(0.3);
    expect(orbFade(true)).not.toContain("linear");
  });

  it("pulls back all the way, never the other way", () => {
    expect(pebbleExitStretch(0)).toBe(1);
    expect(pebbleExitStretch(PEBBLE_EXIT_MS)).toBe(0);
    expect(pebbleExitStretch(PEBBLE_EXIT_MS * 3)).toBe(0);
    for (let t = 0; t < PEBBLE_EXIT_MS; t += 20) expect(pebbleExitStretch(t + 20)).toBeLessThan(pebbleExitStretch(t));
  });

  it("the microphone caption leaves with a closed orb, but not for an answer or for the first words", () => {
    const base = { wasShown: true, shown: false, replying: false, closed: true };
    expect(pillLeaves(base)).toBe(true);
    expect(pillLeaves({ ...base, replying: true })).toBe(false);
    expect(pillLeaves({ ...base, closed: false })).toBe(false);
    expect(pillLeaves({ ...base, wasShown: false })).toBe(false);
    expect(pillLeaves({ ...base, shown: true })).toBe(false);
  });

  it("only an answer that was cut off needs the movement", () => {
    expect(answerLeaves("active", "cleared")).toBe(true);
    expect(answerLeaves("active", undefined)).toBe(true);
    expect(answerLeaves("fading", "cleared")).toBe(false);
    expect(answerLeaves("active", "active")).toBe(false);
    expect(answerLeaves(undefined, "cleared")).toBe(false);
  });

  it("the style sheet takes as long as the code waits", () => {
    const css = readFileSync(new URL("./ghost.css", import.meta.url), "utf8");
    expect(css).toContain(`animation: stage-leave ${CAPTION_LEAVE_MS}ms`);
  });
});
