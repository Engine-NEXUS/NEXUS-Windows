/** Made-up figures for the "AI use and cost" page in a browser tab (`devMocks.ts`), where there is no Rust side. */
import type { AiUsePage, Named, Period, Totals } from "../settings-sidebar/hub/aiCostModel";

const totals = (requests: number, more: Partial<Totals> = {}): Totals => ({
  requests, refused: 0, failed: 0, estimated: 0, costEstimated: 0, unpriced: 0, input: 0, cached: 0, output: 0, audioMs: 0, costPico: 0, listPico: 0, ...more,
});

export function aiUseMock(paidSince: Record<string, number> = {}): AiUsePage {
  const day = (ago: number) => new Date(Date.now() - ago * 86_400_000).toISOString().slice(0, 10);
  const period = (k: number): Period => {
    const speech = totals(40 * k, { audioMs: 160_000 * k, listPico: 4_900_000_000 * k });
    const claude = totals(12 * k, { input: 21_000 * k, output: 1_900 * k, costPico: 3_050_000_000 * k, listPico: 3_050_000_000 * k });
    const sum = totals(52 * k, { ...claude, requests: 52 * k, audioMs: speech.audioMs, listPico: speech.listPico + claude.listPico });
    return {
      totals: sum,
      services: [
        { service: "claude", totals: claude, models: [{ name: "claude-haiku-5-5", totals: claude }] },
        { service: "groq", totals: speech, models: [{ name: "whisper-large-v3", totals: speech }] },
      ],
      purposes: [{ name: "answer", totals: claude }, { name: "command", totals: speech }],
    };
  };
  const days: Named[] = Array.from({ length: 30 }, (_, i) => ({ name: day(29 - i), totals: period(1 + ((i * 7) % 5)).totals }));
  const month = period(20);
  return {
    today: period(1), month, days, months: [{ name: day(0).slice(0, 7), totals: month.totals }], all: month.totals, since: days[0].name,
    limits: [{ service: "groq", model: "whisper-large-v3", unit: "requests", used: 40, limit: 100, reported: false }],
    unreadable: 0, future: 0, bytes: 130_000, maxBytes: 20_971_520, paidSince, prices: [], pricesChecked: day(0),
  };
}
