import { type RefObject, useEffect, useState } from "react";

/** The inner size of the editor's scroller (px), followed as the window or the column changes; `ready` once it is drawn. */
export function usePaneSize(ref: RefObject<HTMLElement>, ready: boolean): { width: number; height: number } {
  const [size, setSize] = useState({ width: 0, height: 0 });
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const measure = () => setSize((s) => (s.width === el.clientWidth && s.height === el.clientHeight ? s : { width: el.clientWidth, height: el.clientHeight }));
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [ref, ready]);
  return size;
}
