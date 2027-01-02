import { useEffect, useRef } from "react";

/** Listen to one event from Rust for as long as the component is shown. Silent outside the app. */
export function useTauriEvent<T>(event: string, onEvent: (payload: T) => void) {
  const latest = useRef(onEvent);
  latest.current = onEvent;
  useEffect(() => {
    let gone = false;
    let unlisten: (() => void) | null = null;
    void import("@tauri-apps/api/event")
      .then(({ listen }) => listen<T>(event, (e) => latest.current(e.payload)))
      .then((fn) => {
        if (gone) fn();
        else unlisten = fn;
      })
      .catch(() => {});
    return () => {
      gone = true;
      unlisten?.();
    };
  }, [event]);
}
