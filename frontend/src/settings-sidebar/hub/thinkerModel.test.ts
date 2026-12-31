import { describe, expect, it } from "vitest";
import { hasOwnAddress, missing, thinkingLine, type ThinkerService } from "./thinkerModel";

const svc = (id: string, over: Partial<ThinkerService> = {}): ThinkerService => ({
  id, label: id, group: "paid", hint: "", keyUrl: "", needsKey: true, hasKey: true, masked: "", model: "m", defaultModel: "m",
  baseUrl: "https://x.y", defaultBaseUrl: "https://x.y", ready: true, ...over,
});

describe("thinkerModel", () => {
  it("says what is missing", () => {
    expect(missing(svc("a"))).toBe("");
    expect(missing(svc("a", { ready: false, hasKey: false }))).toBe("No key");
    expect(missing(svc("a", { ready: false, needsKey: false, hasKey: false, baseUrl: "" }))).toBe("No address");
    expect(missing(svc("a", { ready: false, needsKey: false, hasKey: false }))).toBe("No model");
  });

  it("never claims that a service answers when it cannot", () => {
    const groq = svc("Groq", { group: "free" });
    const claude = svc("Claude", { model: "claude-haiku-5-5" });
    expect(thinkingLine({ active: "Claude", services: [groq, claude] })).toBe("Claude answers with claude-haiku-5-5. If it cannot: Groq.");
    expect(thinkingLine({ active: "Claude", services: [groq, { ...claude, ready: false, hasKey: false }] })).toBe(
      "Claude is not set up yet (no key). Until then: Groq.",
    );
    expect(thinkingLine({ active: "auto", services: [groq, claude] })).toBe("Asked in turn: Groq.");
    expect(thinkingLine({ active: "auto", services: [{ ...groq, hasKey: false }] })).toContain("the NEXUS server answers");
  });

  it("offers no address field where the address is fixed", () => {
    expect(hasOwnAddress(svc("groq"))).toBe(false);
    expect(hasOwnAddress(svc("zai"))).toBe(true);
  });
});
