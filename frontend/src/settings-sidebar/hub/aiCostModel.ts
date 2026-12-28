/** Texts and numbers of the "AI use and cost" page. Pure: no IPC, no clock. The figures come from `ai_usage.rs`. */
import { formatCount } from "./hubModel";

export interface Totals {
  requests: number;
  refused: number;
  failed: number;
  /** Requests whose token count or price is estimated. */
  estimated: number;
  /** The estimated ones that cost something: costPico is exact when this is 0. */
  costEstimated: number;
  /** Answered requests whose price is unknown; they are not part of costPico. */
  unpriced: number;
  input: number;
  cached: number;
  output: number;
  audioMs: number;
  /** What is paid, in pico-dollars (0.000000000001 USD). */
  costPico: number;
  /** The same without any free plan. */
  listPico: number;
}

export interface Named {
  name: string;
  totals: Totals;
}

export interface Period {
  totals: Totals;
  services: { service: string; totals: Totals; models: Named[] }[];
  purposes: Named[];
}

export interface LimitUse {
  service: string;
  model: string;
  unit: "requests" | "tokens" | "seconds";
  used: number;
  limit: number;
  /** The service said so itself, instead of NEXUS counting. */
  reported: boolean;
}

export interface Price {
  service: string;
  model: string;
  from: string;
  overPrompt: number;
  /** Micro-dollars per million tokens, or per hour of audio. */
  rates: { input: number; cached: number; cacheWrite: number; output: number; audioHour: number; minAudioMs: number } | null;
  free: boolean;
  approx: boolean;
  source: string;
  note: string;
}

export interface AiUsePage {
  today: Period;
  month: Period;
  days: Named[];
  months: Named[];
  all: Totals;
  since: string | null;
  limits: LimitUse[];
  unreadable: number;
  future: number;
  bytes: number;
  maxBytes: number;
  paidSince: Record<string, number>;
  prices: Price[];
  pricesChecked: string;
}

const SERVICES: Record<string, string> = {
  groq: "Groq",
  gemini: "Google Gemini",
  cerebras: "Cerebras",
  deepgram: "Deepgram",
  claude: "Claude",
  worker: "NEXUS server",
  elevenlabs: "ElevenLabs",
  openai: "OpenAI",
};

const PURPOSES: Record<string, string> = {
  answer: "Answers",
  background: "Background work",
  desktop: "Working on the desktop",
  screen: "Looking at the screen",
  command: "Understanding your voice",
  captions: "Live captions",
  wake: "Checking the wake word",
  "voice note": "Voice notes",
  "live call": "Live call",
  voice: "Speaking",
  server: "Questions to the NEXUS server",
};

export const serviceName = (id: string): string => SERVICES[id] ?? id;
export const purposeName = (id: string): string => PURPOSES[id] ?? id;

/** Services with a free plan that some people pay for. */
export const PAYABLE = ["groq", "gemini"] as const;

const PICO = 1e12;

/** An amount of money, never rounded down to nothing: "$0.00" is exactly zero. */
export function money(pico: number): string {
  if (!(pico > 0)) return "$0.00";
  const usd = pico / PICO;
  if (usd < 0.0001) return "under $0.0001";
  if (usd < 0.01) return `$${usd.toFixed(4)}`;
  return `$${usd.toLocaleString("en-US", { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
}

/** What something cost, honest about what is not known. */
export function costText(t: Totals): string {
  if (t.unpriced > 0 && t.unpriced >= t.requests - t.refused - t.failed) return "price unknown";
  const about = t.costEstimated > 0 ? "about " : "";
  return about + money(t.costPico) + (t.unpriced > 0 ? " + unknown" : "");
}

/** "8 s", "12 min", "3 h 5 min". */
export function duration(ms: number): string {
  const seconds = Math.ceil(ms / 1000);
  if (seconds < 60) return `${seconds} s`;
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return `${minutes} min`;
  const rest = minutes % 60;
  return `${formatCount(Math.floor(minutes / 60))} h${rest ? ` ${rest} min` : ""}`;
}

const many = (n: number, one: string): string => `${formatCount(n)} ${one}${n === 1 ? "" : "s"}`;

/** "120 requests · 45K tokens in, 3K out · 12 min of audio · 3 refused". Lines break between the parts, not inside. */
export function useText(t: Totals): string {
  const parts = [many(t.requests, "request")];
  if (t.input + t.output > 0) parts.push(`${formatCount(t.input)} tokens in, ${formatCount(t.output)} out`);
  if (t.audioMs > 0) parts.push(`${duration(t.audioMs)} of audio`);
  if (t.estimated > 0) parts.push(t.estimated >= t.requests - t.refused - t.failed ? "estimated" : `${formatCount(t.estimated)} estimated`);
  if (t.refused > 0) parts.push(`${formatCount(t.refused)} refused`);
  if (t.failed > 0) parts.push(`${formatCount(t.failed)} failed`);
  return parts.map((p) => p.replace(/(?<!,) /g, "\u00a0")).join(" · ");
}

/** What a free plan saved: "$2.10 without the free plan", or nothing. */
export const savedText = (t: Totals): string => (t.listPico > t.costPico ? `${money(t.listPico)}\u00a0without\u00a0the\u00a0free\u00a0plan` : "");

/** What needs explaining about the figures of one period, in sentences. */
export function remarks(t: Totals): string[] {
  const out: string[] = [];
  if (t.listPico > t.costPico) out.push(`Without the free plans this would have cost ${money(t.listPico)}.`);
  if (t.unpriced > 0) out.push(`${many(t.unpriced, "request")} went to a model whose price is unknown. The cost leaves them out.`);
  if (t.estimated > 0) out.push(`Estimated for ${many(t.estimated, "request")}: the service sent no token count or has no exact price.`);
  return out;
}

const MONTH = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** "2026-12-28" → "28 Dec", "2026-12" → "Dec 2026". Read as text, so no time zone can move it. */
export function dateText(iso: string): string {
  const [year, month, day] = iso.split("-");
  const name = MONTH[Number(month) - 1];
  if (!name) return iso;
  return day ? `${Number(day)} ${name}` : `${name} ${year}`;
}

export type Measure = "cost" | "requests";

export const measureOf = (t: Totals, by: Measure): number => (by === "cost" ? t.costPico : t.requests);

/** Bar heights in percent. The smallest use is still visible, no use has no bar. */
export function barHeights(days: Named[], by: Measure): number[] {
  const values = days.map((d) => measureOf(d.totals, by));
  const top = Math.max(0, ...values);
  return values.map((v) => (v > 0 && top > 0 ? Math.max(3, (v / top) * 100) : 0));
}

/** "60 of 100 requests" with the share in percent. */
export function limitText(l: LimitUse): { text: string; percent: number } {
  const unit = l.unit === "seconds" ? "of audio" : l.unit;
  const n = (x: number) => (l.unit === "seconds" ? duration(x * 1000) : formatCount(x));
  return { text: `${n(l.used)} of ${n(l.limit)} ${unit}`, percent: l.limit > 0 ? Math.min(100, Math.round((l.used / l.limit) * 100)) : 0 };
}

/** One row of the price list in words. */
export function priceText(p: Price): string {
  const r = p.rates;
  if (!r) return p.free ? "free plan" : "price unknown";
  const usd = (micro: number) => `$${(micro / 1e6).toLocaleString("en-US", { minimumFractionDigits: 2, maximumFractionDigits: 4 })}`;
  if (r.audioHour > 0) return `${usd(r.audioHour)} per hour of audio${r.minAudioMs ? `, at least ${r.minAudioMs / 1000} s per request` : ""}`;
  const cache = r.cached === r.input ? "" : `, ${usd(r.cached)} from its cache`;
  return `${usd(r.input)} in${cache}, ${usd(r.output)} out per million tokens`;
}

/** When a row holds, if not always: "from 1 Jan 2027", "prompts over 100K tokens". */
export function priceWhen(p: Price): string {
  const parts: string[] = [];
  if (p.from) parts.push(`from ${dateText(p.from)} ${p.from.slice(0, 4)}`);
  if (p.overPrompt > 0) parts.push(`prompts over ${formatCount(p.overPrompt)} tokens`);
  return parts.join(", ");
}

/** "2.3 MB". */
export const megabytes = (bytes: number): string => `${(bytes / 1048576).toFixed(1)} MB`;

/** The `aiPaidSince` setting after a switch is flipped. */
export function withPaid(now: Record<string, number>, service: string, paid: boolean, unixSeconds: number): Record<string, number> {
  const next = { ...now };
  if (paid) next[service] = unixSeconds;
  else delete next[service];
  return next;
}
