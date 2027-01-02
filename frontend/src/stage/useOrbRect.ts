import { useEffect, useRef } from "react";

/** Where the orb is, in physical pixels, as Rust sends it. */
export interface OrbRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/**
 * Call `onRect` with the place of the orb: once now (asked, because an event sent before this window listened is lost)
 * and at every move.
 */
export function useOrbRect(onRect: (rect: OrbRect) => void) {
  const latest = useRef(onRect);
  latest.current = onRect;
  useEffect(() => {
    let gone = false;
    let unlisten: (() => void) | null = null;
    void (async () => {
      const { listen } = await import("@tauri-apps/api/event");
      const stop = await listen<OrbRect>("stage:orb_rect", (event) => {
        if (event.payload) latest.current(event.payload);
      });
      if (gone) return stop();
      unlisten = stop;
      try {
        const { invoke } = await import("@tauri-apps/api/core");
        const pending = await invoke<OrbRect | null>("get_pending_orb_rect");
        if (pending && !gone) latest.current(pending);
      } catch {
        /* non-Tauri (tests) — no-op */
      }
    })();
    return () => {
      gone = true;
      unlisten?.();
    };
  }, []);
}
