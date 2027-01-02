/** Stored sign-in tokens are encrypted, and everything around them still works. Drives the real Worker. */

import worker from "../index";
import { openToken, sealToken } from "../token_vault";
import { miniD1 } from "./mini_d1";

const KEY = btoa(String.fromCharCode(...new Uint8Array(32).fill(7)));
const OTHER_KEY = btoa(String.fromCharCode(...new Uint8Array(32).fill(8)));
const ADMIN = "admin-secret-token";

describe("token vault", () => {
  const env = { NEXUS_TOKEN_KEY: KEY };

  it("opens what it sealed, and never stores it readable", async () => {
    const stored = await sealToken(env, "u1", "google", "ya29.secret");
    expect(stored).not.toContain("secret");
    expect(await openToken(env, "u1", "google", stored)).toBe("ya29.secret");
    expect(await sealToken(env, "u1", "google", "ya29.secret")).not.toBe(stored);
  });

  it("does not open under another user, provider or key, or after a change", async () => {
    const stored = await sealToken(env, "u1", "google", "t");
    expect(await openToken(env, "u2", "google", stored)).toBeNull();
    expect(await openToken(env, "u1", "github", stored)).toBeNull();
    expect(await openToken({ NEXUS_TOKEN_KEY: OTHER_KEY }, "u1", "google", stored)).toBeNull();
    expect(await openToken({}, "u1", "google", stored)).toBeNull();
    expect(await openToken(env, "u1", "google", stored.slice(0, -4) + "AAAA")).toBeNull();
  });

  it("reads rows from before the key, and works without one", async () => {
    expect(await openToken(env, "u1", "github", "gho_old")).toBe("gho_old");
    expect(await sealToken({}, "u1", "github", "gho_x")).toBe("gho_x");
    expect(await openToken(env, "u1", "github", null)).toBeNull();
  });
});

describe("sign-in, read and refresh through the Worker", () => {
  const call = (path: string, method: string, headers: Record<string, string>, body?: unknown) =>
    new Request(`https://w.test${path}`, {
      method, headers: { "Content-Type": "application/json", ...headers }, body: body && JSON.stringify(body),
    });

  async function setup() {
    const db = miniD1();
    const env: any = {
      DB: db, AI: { run: async () => ({}) }, MIGRATION_MODE: "strict", NEXUS_ADMIN_IDENTITY_TOKEN: ADMIN,
      NEXUS_TOKEN_KEY: KEY, GOOGLE_CLIENT_ID: "gid", GOOGLE_CLIENT_SECRET: "gs",
    };
    const claim = await (await worker.fetch(call("/v1/profiles/claim", "POST", {}, {
      provisional_user_id: "u", device_name: "Laptop", os: "windows",
    }), env)).json() as any;
    await worker.fetch(call("/v1/admin/profiles/approve", "POST", { Authorization: `Bearer ${ADMIN}` }, {
      profile_id: claim.profile_id, quota_tier: "default",
    }), env);
    const auth = {
      Authorization: `Bearer ${claim.device_token}`, "X-Nexus-Profile-Id": claim.profile_id, "X-Nexus-Device-Id": claim.device_id,
    };
    return { env, auth, row: () => db._t.oauth_tokens.get(`${claim.profile_id}:google`) };
  }

  afterEach(() => vi.unstubAllGlobals());

  it("encrypts at sign-in and at refresh, and keeps a refresh token the provider did not replace", async () => {
    const { env, auth, row } = await setup();
    const refreshedWith: string[] = [];
    vi.stubGlobal("fetch", async (url: string, init?: any) => {
      if (String(url).includes("userinfo")) return Response.json({ email: "a@b.test" });
      const sent = new URLSearchParams(init.body);
      if (sent.get("grant_type") === "refresh_token") {
        refreshedWith.push(sent.get("refresh_token")!);
        return Response.json({ access_token: "access-2", expires_in: 3600 });
      }
      return Response.json({ access_token: "access-1", refresh_token: "refresh-1", expires_in: 3600 });
    });

    const exchanged = await worker.fetch(call("/oauth/exchange", "POST", auth, { provider: "google", code: "c" }), env);
    expect(exchanged.status).toBe(200);
    expect(row().access_token).toMatch(/^enc1:/);
    expect(row().refresh_token).toMatch(/^enc1:/);

    const read = async () => {
      const r = await worker.fetch(call("/oauth/google-token", "GET", auth), env);
      return { status: r.status, text: await r.text() };
    };
    expect((await read()).text).toContain("access-1");

    for (let i = 1; i <= 2; i++) {
      row().expires_at = 1;
      expect((await read()).text).toContain("access-2");
      expect(row().access_token).toMatch(/^enc1:/);
    }
    expect(refreshedWith).toEqual(["refresh-1", "refresh-1"]);

    env.NEXUS_TOKEN_KEY = OTHER_KEY;
    expect((await read()).status).toBe(404);
  });
});
