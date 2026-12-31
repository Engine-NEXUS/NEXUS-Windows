import { useEffect, useLayoutEffect, useRef, useState } from "react";
import "./tour.css";
import "./screen-marks.css";
import { Annotation } from "./annotations/Annotation";
import { resetPointerTrail } from "./annotations/pointerTrail";
import { captionPlace, placeMarks, type Mark, type PlacedMark } from "./screenMarksModel";

/**
 * "Where is the save button", "circle the total": marks in the window in front (`screen_point.rs`). Only a picture: clicks
 * go through, and Rust takes the marks away after a few seconds, when the window changes, and with the next command.
 */
export function ScreenMarks() {
  const [marks, setMarks] = useState<Mark[]>([]);
  const [entered, setEntered] = useState(false);

  useEffect(() => {
    let gone = false;
    let unlisten: (() => void) | null = null;
    void import("@tauri-apps/api/event")
      .then(({ listen }) => listen<{ marks?: Mark[] }>("stage:marks", (e) => setMarks(e.payload?.marks ?? [])))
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

  // The drawing starts one picture after the mark is there. Rust's own timer clears; ours is for a lost message.
  useEffect(() => {
    if (marks.length === 0) {
      setEntered(false);
      resetPointerTrail();
      return;
    }
    const raf = requestAnimationFrame(() => setEntered(true));
    const t = setTimeout(() => setMarks([]), 22_000);
    return () => {
      cancelAnimationFrame(raf);
      clearTimeout(t);
    };
  }, [marks]);

  if (marks.length === 0) return null;
  const viewport = { w: window.innerWidth, h: window.innerHeight };
  const placed = placeMarks(marks, window.devicePixelRatio || 1);
  return (
    <div aria-hidden="true">
      <svg className={`tour-svg${entered ? " in" : ""}`} width={viewport.w} height={viewport.h}>
        {placed.map((m, i) => (
          <Annotation key={m.id} style={m.style} target={m.rect} link={null} thumb={null} viewport={viewport} live={entered} idx={i} />
        ))}
      </svg>
      {placed.filter((m) => m.label).map((m) => (
        <MarkLabel key={m.id} mark={m} />
      ))}
    </div>
  );
}

function MarkLabel({ mark }: { mark: PlacedMark }) {
  const ref = useRef<HTMLSpanElement | null>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const at = captionPlace(mark.rect, { w: el.offsetWidth, h: el.offsetHeight }, { w: window.innerWidth, h: window.innerHeight });
    el.style.left = `${at.left}px`;
    el.style.top = `${at.top}px`;
  }, [mark]);
  return (
    <span ref={ref} className="screen-mark-label" dir="auto">
      {mark.label}
    </span>
  );
}
