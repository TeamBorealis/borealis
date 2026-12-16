import { type RefObject, useEffect, useState } from "react";

/** The inner size of a pane (px) and whether it has been measured yet (Fit is known only then). */
export interface PaneSize {
  width: number;
  height: number;
  measured: boolean;
}

/** The inner size of the editor's scroller (px), followed as the window or the column changes; `ready` once it is drawn. */
export function usePaneSize(ref: RefObject<HTMLElement>, ready: boolean): PaneSize {
  const [size, setSize] = useState<PaneSize>({ width: 0, height: 0, measured: false });
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const measure = () => setSize((s) => (s.measured && s.width === el.clientWidth && s.height === el.clientHeight ? s
      : { width: el.clientWidth, height: el.clientHeight, measured: true }));
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [ref, ready]);
  return size;
}
