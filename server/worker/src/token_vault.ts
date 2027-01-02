/**
 * Encrypts the Google, GitHub and Swiggy sign-in tokens before they are stored in D1.
 *
 * The key is the Worker secret NEXUS_TOKEN_KEY (32 random bytes, base64), so a copy of the database alone opens no
 * account. Each value is bound to its user and provider: moved to another row, it no longer opens.
 *
 * Without the secret, tokens are stored as before, so a deploy never breaks sign-in. Rows from before the secret stay
 * readable and are encrypted at their next refresh or sign-in.
 */

const PREFIX = "enc1:";

export interface VaultEnv {
  NEXUS_TOKEN_KEY?: string;
}

async function aesKey(raw: string): Promise<CryptoKey> {
  const bytes = Uint8Array.from(atob(raw), (c) => c.charCodeAt(0));
  if (bytes.length !== 32) throw new Error("NEXUS_TOKEN_KEY must be 32 bytes in base64");
  return crypto.subtle.importKey("raw", bytes, "AES-GCM", false, ["encrypt", "decrypt"]);
}

const params = (iv: Uint8Array, userId: string, provider: string) => ({
  name: "AES-GCM",
  iv,
  additionalData: new TextEncoder().encode(JSON.stringify([userId, provider])),
});

export async function sealToken(env: VaultEnv, userId: string, provider: string, token: string): Promise<string> {
  if (!env.NEXUS_TOKEN_KEY) return token;
  const iv = crypto.getRandomValues(new Uint8Array(12));
  const cipher = new Uint8Array(await crypto.subtle.encrypt(
    params(iv, userId, provider), await aesKey(env.NEXUS_TOKEN_KEY), new TextEncoder().encode(token),
  ));
  return PREFIX + btoa(String.fromCharCode(...iv, ...cipher));
}

/** `null` when the value cannot be opened (key missing or changed): the user then signs in again. */
export async function openToken(env: VaultEnv, userId: string, provider: string, stored: unknown): Promise<string | null> {
  if (typeof stored !== "string" || !stored) return null;
  if (!stored.startsWith(PREFIX)) return stored;
  if (!env.NEXUS_TOKEN_KEY) return null;
  try {
    const bytes = Uint8Array.from(atob(stored.slice(PREFIX.length)), (c) => c.charCodeAt(0));
    const plain = await crypto.subtle.decrypt(
      params(bytes.slice(0, 12), userId, provider), await aesKey(env.NEXUS_TOKEN_KEY), bytes.slice(12),
    );
    return new TextDecoder().decode(plain);
  } catch {
    console.error(`stored ${provider} token cannot be opened; the user has to sign in again`);
    return null;
  }
}
