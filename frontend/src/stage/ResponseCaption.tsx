import { useEffect, useRef, useState } from "react";
import { initCaptionListener, onCaptionLineUpdate, CaptionLineEvent } from "../audio/captionScheduler";
import { onSpeechStageLine, setSpeechCaptionReady, speechStageActive } from "../audio/speechStage";
import { captionSlot } from "./layoutSlots";
import { answerLeaves, CAPTION_LEAVE_MS } from "./stageLeave";

interface OrbRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/**
 * ResponseCaption — the spoken reply's text, appearing line-by-line / clause-by-clause
 * outside the black capsule (top dock: below the capsule; bottom dock: above the capsule).
 * Synchronized with the Voice Orb: holds the orb alive until the final line clears.
 */
export function ResponseCaption() {
  const [rect, setRect] = useState<OrbRect | null>(null);
  const [lineEvent, setLine] = useState<CaptionLineEvent | null>(null);
  // An answer that is cut off (the owner closed the orb): its last line moves away instead of being removed at once.
  const [leaving, setLeaving] = useState<string | null>(null);
  const lastLine = useRef<CaptionLineEvent | null>(null);
  const setLineEvent = (event: CaptionLineEvent | null) => {
    const last = lastLine.current;
    lastLine.current = event;
    if (last?.text?.trim() && answerLeaves(last.phase, event?.phase)) setLeaving(last.text);
    else if (event && event.phase !== "cleared") setLeaving(null);
    setLine(event);
  };
  useEffect(() => {
    if (leaving === null) return;
    const t = setTimeout(() => setLeaving(null), CAPTION_LEAVE_MS);
    return () => clearTimeout(t);
  }, [leaving]);
  useEffect(() => {
    setSpeechCaptionReady(Boolean(rect));
    return () => setSpeechCaptionReady(false);
  }, [rect]);

  useEffect(() => {
    initCaptionListener();
    const unsub = onCaptionLineUpdate((event, done) => {
      if (speechStageActive()) return;
      setLineEvent(event);
      if (done && event.phase === "cleared") {
        setLineEvent(null);
      }
    });
    const unsubStage = onSpeechStageLine((event) => setLineEvent(event));
    return () => {
      unsub();
      unsubStage();
    };
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | null = null;
    void (async () => {
      const { listen } = await import("@tauri-apps/api/event");
      unlisten = await listen<OrbRect>("stage:orb_rect", (event) => {
        if (event.payload) setRect(event.payload);
      });
      try {
        const { invoke } = await import("@tauri-apps/api/core");
        const pending = await invoke<OrbRect | null>("get_pending_orb_rect");
        if (pending) setRect(pending);
      } catch {
        /* non-Tauri (tests) — no-op */
      }
    })();
    return () => {
      unlisten?.();
    };
  }, []);

  // Position/opacity applied via direct DOM mutation, not React's `style`
  // prop — the stage window's CSP makes inline styles a silent no-op.
  // Slot is user-tuned (caption-tuner 2026-10-09: center-x 51.5%,
  // top 89%): percentages of the fullscreen stage, so they scale from
  // the tuner's 2133x1056 viewport to any screen size.
  const applyPosition = (el: HTMLDivElement | null) => {
    if (!el || !rect) return;
    const dpr = window.devicePixelRatio || 1;
    const topY = rect.y / dpr;
    const isTop = topY < (typeof window !== "undefined" ? window.innerHeight / 2 : 540);

    if (isTop) {
      const slot = captionSlot({ w: window.innerWidth, h: window.innerHeight });
      const centerX = slot.x + slot.w / 2;
      const y = slot.y;
      el.style.transform = `translate(${centerX}px, ${y}px) translateX(-50%)`;
    } else {
      // Bottom-dock fallback (untuned): keep the legacy above-orb slot
      // so the caption never collides with a bottom-docked orb.
      const centerX = window.innerWidth / 2;
      const bottomY = (rect.y + rect.h) / dpr;
      el.style.transform = `translate(${centerX}px, ${bottomY + 20}px) translateX(-50%)`;
    }
    el.style.opacity = leaving !== null || (lineEvent && lineEvent.phase !== "cleared") ? "1" : "0";
  };

  const captionRef = useRef<HTMLDivElement | null>(null);
  useEffect(() => {
    applyPosition(captionRef.current);
  }, [rect, lineEvent, leaving]);

  const gone = !lineEvent || lineEvent.phase === "cleared";
  if (!rect || (gone && leaving === null)) return null;

  const currentText = (gone ? leaving : lineEvent.text) || "";
  if (!currentText.trim()) return null;

  const phaseClass =
    gone || lineEvent.phase === "active"
      ? "caption-black-capsule--active"
      : lineEvent.phase === "fading"
      ? "caption-black-capsule--fading"
      : "";

  return (
    <div
      className={`response-caption response-caption--black ${gone ? "stage-leaving" : ""}`}
      ref={(el) => {
        captionRef.current = el;
        applyPosition(el);
      }}
    >
      <div className={`caption-black-capsule ${phaseClass}`}>
        <span className="caption-black-text">{currentText}</span>
      </div>
    </div>
  );
}

