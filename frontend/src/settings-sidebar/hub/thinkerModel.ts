/** The API Keys page: which AI service does what (src-tauri/src/thinker.rs, docs/changes/303). */
export interface ThinkerService {
  id: string;
  label: string;
  group: "free" | "paid" | "open" | "own";
  hint: string;
  keyUrl: string;
  needsKey: boolean;
  hasKey: boolean;
  masked: string;
  model: string;
  defaultModel: string;
  baseUrl: string;
  defaultBaseUrl: string;
  /** Key, model and address are there. */
  ready: boolean;
}

export interface ThinkerList {
  /** A service id, or "auto": the free services in turn. */
  active: string;
  services: ThinkerService[];
}

export const AUTO = "auto";

/** NEXUS has always asked these three itself, at one fixed address. */
const FIXED_ADDRESS = new Set(["groq", "gemini", "cerebras"]);
export const hasOwnAddress = (s: ThinkerService) => !FIXED_ADDRESS.has(s.id);

/** What is still missing before this service can answer, or "" when nothing is. */
export function missing(s: ThinkerService): string {
  if (s.ready) return "";
  if (s.needsKey && !s.hasKey) return "No key";
  return !s.baseUrl ? "No address" : "No model";
}

/** One sentence under the choice: who answers now. */
export function thinkingLine(list: ThinkerList): string {
  const chosen = list.services.find((s) => s.id === list.active);
  const free = list.services.filter((s) => s.group === "free" && s.hasKey && s.id !== list.active).map((s) => s.label);
  const behind = free.length ? free.join(", then ") : "the NEXUS server";
  if (!chosen) return free.length ? `Asked in turn: ${behind}.` : "No free service has a key yet, so the NEXUS server answers.";
  if (!chosen.ready) return `${chosen.label} is not set up yet (${missing(chosen).toLowerCase()}). Until then: ${behind}.`;
  return `${chosen.label} answers with ${chosen.model}. If it cannot: ${behind}.`;
}
