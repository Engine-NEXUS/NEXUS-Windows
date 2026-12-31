import { useEffect, useRef, useState, type CSSProperties } from "react";
import "./hand-cursors.css";
import { FLY_MS, LOST_MS, newRings, nextHands, RING_MS, withoutHome, type Drawn, type HandsEvent, type Ring } from "./handCursorsModel";

interface OrbRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/**
 * The four coloured cursors of a plan (`hands_run.rs`). Only a picture: clicks go through, and nothing waits for it.
 * They fly out of the orb, stand on their targets and fly back.
 */
export function HandCursors() {
  const [hands, setHands] = useState<Drawn[]>([]);
  const [rings, setRings] = useState<Ring[]>([]);
  const orb = useRef({ left: window.innerWidth / 2, top: 0 });
  const ringId = useRef(1);

  useEffect(() => {
    let gone = false;
    const offs: (() => void)[] = [];
    const orbAt = (r: OrbRect | null) => {
      const scale = window.devicePixelRatio || 1;
      if (r) orb.current = { left: (r.x + r.w / 2) / scale, top: (r.y + r.h / 2) / scale };
    };
    void (async () => {
      const { listen } = await import("@tauri-apps/api/event");
      const subs = await Promise.all([
        listen<HandsEvent>("stage:hands", (e) => {
          const scale = window.devicePixelRatio || 1;
          const event = e.payload ?? {};
          setHands((before) => nextHands(before, event, scale, orb.current));
          const fresh = newRings(event, scale, ringId.current);
          ringId.current += fresh.length;
          if (fresh.length > 0) setRings((r) => [...r, ...fresh]);
        }),
        listen<OrbRect>("stage:orb_rect", (e) => orbAt(e.payload)),
      ]);
      if (gone) subs.forEach((off) => off());
      else offs.push(...subs);
      const { invoke } = await import("@tauri-apps/api/core");
      orbAt(await invoke<OrbRect | null>("get_pending_orb_rect"));
    })().catch(() => {});
    return () => {
      gone = true;
      offs.forEach((off) => off());
    };
  }, []);

  useEffect(() => {
    if (hands.length === 0) return;
    const home = hands.some((h) => h.home);
    const t = setTimeout(() => setHands(home ? withoutHome : []), home ? FLY_MS + 30 : LOST_MS);
    return () => clearTimeout(t);
  }, [hands]);

  useEffect(() => {
    if (rings.length === 0) return;
    const newest = rings[rings.length - 1].id;
    const t = setTimeout(() => setRings((r) => r.filter((x) => x.id > newest)), RING_MS);
    return () => clearTimeout(t);
  }, [rings]);

  if (hands.length === 0 && rings.length === 0) return null;
  const place = (at: { n: number; left: number; top: number }) =>
    ({ "--x": `${at.left}px`, "--y": `${at.top}px`, "--orb-x": `${orb.current.left}px`, "--orb-y": `${orb.current.top}px`, "--hand": `var(--stage-hand-${at.n})` }) as CSSProperties;
  return (
    <div className="hand-cursors" style={{ "--fly": `${FLY_MS}ms`, "--ring": `${RING_MS}ms` } as CSSProperties} aria-hidden="true">
      {rings.map((r) => (
        <span key={`ring-${r.id}`} className="hand-ring" style={place(r)} />
      ))}
      {hands.map((h) => (
        <span key={h.n} className={`hand-cursor${h.waits ? " hand-cursor--waits" : ""}${h.home ? " hand-cursor--home" : ""}`} style={place(h)}>
          <svg viewBox="0 0 24 24" width="26" height="26">
            <path d="M3 2 L3 19 L8 14.5 L11.5 22 L14.8 20.5 L11.4 13.3 L18 13 Z" />
          </svg>
          <b>{h.n}</b>
        </span>
      ))}
    </div>
  );
}
