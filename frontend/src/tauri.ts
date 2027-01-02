/** Is this page running inside the NEXUS app, and not in a plain browser tab or a test? */
export function isTauri(): boolean {
  return typeof window !== "undefined" && typeof (window as any).__TAURI_INTERNALS__ !== "undefined";
}

/** Ask Rust. The Tauri code is loaded only when it is needed. */
export async function tauriInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri()) throw new Error("Not in Tauri");
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(cmd, args);
}

/** Open a web page in the owner's browser. */
export function openExternal(url: string) {
  if (!isTauri()) {
    window.open(url, "_blank");
    return;
  }
  import("@tauri-apps/plugin-shell")
    .then(({ open }) => open(url))
    .catch(() => window.open(url, "_blank"));
}
