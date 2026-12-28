import { useEffect, useState } from "react";
import "./number-badges.css";
import { badgePositions, type Badge } from "./numberBadgesModel";

/**
 * "Show numbers": a number beside every button of the window in front (`screen_numbers.rs`). Only a picture: clicks go
 * through, and Rust takes the numbers away after 20 seconds, after a click, and with the next command.
 */
export function NumberBadges() {
  const [badges, setBadges] = useState<Badge[]>([]);

  useEffect(() => {
    let gone = false;
    let unlisten: (() => void) | null = null;
    void import("@tauri-apps/api/event")
      .then(({ listen }) => listen<{ badges?: Badge[] }>("stage:numbers", (e) => setBadges(e.payload?.badges ?? [])))
      .then((fn) => {
        if (gone) fn();
        else unlisten = fn;
      })
      .catch(() => {});
    return () => {
      gone = true;
      unlisten?.();
    };
  }, []);

  // Rust's own timer clears them; this one is for the case that its message is lost.
  useEffect(() => {
    if (badges.length === 0) return;
    const t = setTimeout(() => setBadges([]), 21_000);
    return () => clearTimeout(t);
  }, [badges]);

  if (badges.length === 0) return null;
  return (
    <div className="number-badges" aria-hidden="true">
      {badgePositions(badges, window.devicePixelRatio || 1).map((b) => (
        <span key={b.n} className="number-badge" style={{ left: b.left, top: b.top }}>
          {b.n}
        </span>
      ))}
    </div>
  );
}
