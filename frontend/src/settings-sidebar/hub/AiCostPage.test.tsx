import { describe, expect, it, vi } from "vitest";
import { renderToString } from "react-dom/server";
import { AiCostPage } from "./AiCostPage";
import { aiUseMock } from "../../settings/aiUseMock";
import type { AiUsePage } from "./aiCostModel";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn().mockResolvedValue(null) }));

const html = (page?: AiUsePage, error?: string) => renderToString(<AiCostPage initialPage={page} initialError={error} />).replace(/\u00a0/g, " ");

describe("AiCostPage", () => {
  it("shows today, the month, services, purposes, limits and the clear button", () => {
    const out = html(aiUseMock());
    for (const text of ["Today", "This month", "Last 30 days", "Claude", "claude-haiku-5-5", "Groq", "Answers", "Understanding your voice", "40% used", "40 of 100 requests", "I pay for Groq", "Prices used", "Clear records"]) {
      expect(out).toContain(text);
    }
    expect(out).toContain("counted by NEXUS over the last 24 hours");
  });

  it("shows an unknown price in words", () => {
    const page = aiUseMock();
    const s = page.today.services[0];
    s.service = "somebody";
    s.models = [{ name: "new-model-9", totals: s.totals }];
    s.totals = { ...s.totals, costPico: 0, listPico: 0, unpriced: s.totals.requests };
    expect(html(page)).toMatch(/somebody<\/span><span class="ac-line-cost">price unknown/);
  });

  it("reports damaged records and a clock that was wrong", () => {
    const out = html({ ...aiUseMock(), unreadable: 1, future: 2 });
    expect(out).toContain("1 damaged record was skipped.");
    expect(out).toContain("2 records have a date after today");
    expect(html(aiUseMock())).not.toContain("damaged");
  });

  it("shows an error with a retry button instead of figures", () => {
    const out = html(undefined, "AI use is not being recorded");
    expect(out).toContain("AI use is not being recorded");
    expect(out).toContain("Retry");
    expect(html()).toContain("Loading");
  });

  it("marks the plan the user pays for", () => {
    expect(html(aiUseMock({ groq: 1 })).match(/aria-checked="true"[^>]*>(?:(?!role="switch").)*I pay for Groq/)).not.toBeNull();
  });
});
