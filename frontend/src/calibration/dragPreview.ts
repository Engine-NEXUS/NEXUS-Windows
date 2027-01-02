import type { PointerEvent as ReactPointerEvent } from "react";
import { positionToPct } from "./geometry";

/**
 * Drag a preview over the full-screen stage and tell Rust where it is, about 60 times a second; Rust clamps, applies and
 * stores. The stage covers the whole screen from (0,0), so the pointer's place in the page is its place on the screen.
 * `host` is what moves, `size` its side in CSS pixels, read at every move.
 */
export function dragPreview(e: ReactPointerEvent, host: HTMLElement, size: () => number) {
  e.preventDefault();
  const hostRect = host.getBoundingClientRect();
  const offsetX = e.clientX - hostRect.left;
  const offsetY = e.clientY - hostRect.top;

  void (async () => {
    const [{ invoke }, { currentMonitor }] = await Promise.all([
      import("@tauri-apps/api/core"),
      import("@tauri-apps/api/window"),
    ]);
    const mon = await currentMonitor();
    if (!mon) return;
    const dpr = mon.scaleFactor;
    let last: PointerEvent | null = null;
    let timer: ReturnType<typeof setTimeout> | null = null;

    // Only the latest place matters.
    const report = () => {
      timer = null;
      if (!last) return;
      const side = Math.round(size() * dpr);
      const left = Math.round((last.clientX - offsetX) * dpr);
      const top = Math.round((last.clientY - offsetY) * dpr);
      last = null;
      const { h, v } = positionToPct(left, top, side, side, mon.size.width, mon.size.height, 20 * dpr);
      void invoke("calibration_report_position", { hPct: h, vPct: v }).catch(() => {});
    };
    const handleMove = (ev: PointerEvent) => {
      last = ev;
      timer ??= setTimeout(report, 16);
    };
    const handleUp = (ev: PointerEvent) => {
      window.removeEventListener("pointermove", handleMove);
      window.removeEventListener("pointerup", handleUp);
      if (timer) clearTimeout(timer);
      last = ev;
      report();
    };
    window.addEventListener("pointermove", handleMove);
    window.addEventListener("pointerup", handleUp);
  })();
}
