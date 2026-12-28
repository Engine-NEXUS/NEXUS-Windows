import { describe, expect, it } from "vitest";
import {
  barHeights,
  costText,
  dateText,
  duration,
  limitText,
  money,
  priceText,
  priceWhen,
  purposeName,
  remarks,
  savedText,
  serviceName,
  useText,
  withPaid,
  type LimitUse,
  type Price,
  type Totals,
} from "./aiCostModel";

const t = (more: Partial<Totals> = {}): Totals => ({
  requests: 0, refused: 0, failed: 0, estimated: 0, costEstimated: 0, unpriced: 0, input: 0, cached: 0, output: 0, audioMs: 0, costPico: 0, listPico: 0, ...more,
});
const USD = 1e12;
const plain = (s: string) => s.replace(/\u00a0/g, " ");

describe("AI use and cost texts", () => {
  it("never rounds a cost down to nothing", () => {
    expect([0, 1, 0.0001 * USD, 0.0042 * USD, 0.01 * USD, 0.994 * USD, 1234.5 * USD].map(money)).toEqual([
      "$0.00", "under $0.0001", "$0.0001", "$0.0042", "$0.01", "$0.99", "$1,234.50",
    ]);
  });

  it("says when a price is unknown, and never shows it as 0", () => {
    expect(costText(t({ requests: 5, unpriced: 3, refused: 1, failed: 1 }))).toBe("price unknown");
    expect(costText(t({ requests: 5, unpriced: 3 }))).toBe("$0.00 + unknown");
    expect(costText(t({ requests: 5, unpriced: 1, costPico: USD }))).toBe("$1.00 + unknown");
    expect(costText(t({ requests: 5 }))).toBe("$0.00");
  });

  it("says about only when the cost itself is estimated", () => {
    expect(costText(t({ requests: 5, estimated: 3, costPico: USD }))).toBe("$1.00");
    expect(costText(t({ requests: 5, estimated: 3, costEstimated: 1, costPico: USD }))).toBe("about $1.00");
  });

  it("puts the use in words", () => {
    expect(plain(useText(t({ requests: 1 })))).toBe("1 request");
    expect(plain(useText(t({ requests: 1200, input: 45_000, output: 3_100, audioMs: 720_000, refused: 3, failed: 1 })))).toBe(
      "1.2K requests · 45K tokens in, 3.1K out · 12 min of audio · 3 refused · 1 failed",
    );
    expect(plain(useText(t({ requests: 3, refused: 1, estimated: 2, input: 90, output: 5 })))).toBe("3 requests · 90 tokens in, 5 out · estimated · 1 refused");
    expect(plain(useText(t({ requests: 3, estimated: 2 })))).toBe("3 requests · 2 estimated");
    expect([400, 59_000, 59_900, 3_600_000, 11_100_000].map(duration)).toEqual(["1 s", "59 s", "1 min", "1 h", "3 h 5 min"]);
  });

  it("explains free plans, unknown prices and estimates only when there are any", () => {
    expect(remarks(t({ requests: 3 }))).toEqual([]);
    const all = remarks(t({ requests: 9, listPico: 2 * USD, unpriced: 1, estimated: 2 }));
    expect(all[0]).toContain("$2.00");
    expect(all[1]).toMatch(/^1 request went to a model whose price is unknown/);
    expect(all[2]).toMatch(/^Estimated for 2 requests/);
    expect(savedText(t({ listPico: USD, costPico: USD }))).toBe("");
    expect(plain(savedText(t({ listPico: USD })))).toBe("$1.00 without the free plan");
  });

  it("reads dates as text, whatever the time zone", () => {
    expect([dateText("2026-12-28"), dateText("2026-01-01"), dateText("2026-12"), dateText("odd")]).toEqual(["28 Dec", "1 Jan", "Dec 2026", "odd"]);
  });

  it("keeps a small day visible and an empty day empty", () => {
    const days = [0, 1, 500, 1000].map((n) => ({ name: "d", totals: t({ requests: n }) }));
    expect(barHeights(days, "requests")).toEqual([0, 3, 50, 100]);
    expect(barHeights(days, "cost")).toEqual([0, 0, 0, 0]);
  });

  it("shows a limit in its own unit and stops at 100 percent", () => {
    const l: LimitUse = { service: "groq", model: "m", unit: "requests", used: 60, limit: 100, reported: false };
    expect(limitText(l)).toEqual({ text: "60 of 100 requests", percent: 60 });
    expect(limitText({ ...l, used: 130 }).percent).toBe(100);
    expect(limitText({ ...l, unit: "seconds", used: 1800, limit: 7200 }).text).toBe("30 min of 2 h of audio");
  });

  it("puts a price in words", () => {
    const p: Price = {
      service: "claude", model: "m", from: "", overPrompt: 0, free: false, approx: false, source: "", note: "",
      rates: { input: 100_000, cached: 10_000, cacheWrite: 125_000, output: 500_000, audioHour: 0, minAudioMs: 0 },
    };
    expect(priceText(p)).toBe("$0.10 in, $0.01 from its cache, $0.50 out per million tokens");
    expect(priceText({ ...p, rates: { ...p.rates!, audioHour: 111_000, minAudioMs: 10_000 } })).toBe("$0.111 per hour of audio, at least 10 s per request");
    expect([priceText({ ...p, rates: null }), priceText({ ...p, rates: null, free: true })]).toEqual(["price unknown", "free plan"]);
    expect(priceWhen({ ...p, from: "2027-01-01", overPrompt: 100_000 })).toBe("from 1 Jan 2027, prompts over 100K tokens");
  });

  it("keeps an unknown service or purpose readable", () => {
    expect([serviceName("groq"), serviceName("new"), purposeName("wake"), purposeName("new")]).toEqual(["Groq", "new", "Checking the wake word", "new"]);
  });

  it("changes one plan and leaves the other", () => {
    expect(withPaid({ gemini: 5 }, "groq", true, 9)).toEqual({ gemini: 5, groq: 9 });
    expect(withPaid({ gemini: 5, groq: 9 }, "groq", false, 11)).toEqual({ gemini: 5 });
  });
});
