import { type RefObject, useEffect, useState } from "react";
import type { PaperGeometry } from "./geometry";

/** CSS px per pt. */
const PX_PER_PT = 4 / 3;
/** Room around the page inside the canvas (px). */
const STAGE_PAD_PX = 40;
const MIN_SCALE = 0.3;

/** The scale that fits the whole page in the canvas (zoom "Fit"). */
export function fitScale(widthPx: number, heightPx: number, g: PaperGeometry): number {
  if (widthPx <= 0 || heightPx <= 0) return 1;
  const s = Math.min((widthPx - STAGE_PAD_PX) / (g.width * PX_PER_PT), (heightPx - STAGE_PAD_PX) / (g.height * PX_PER_PT));
  return Math.max(MIN_SCALE, Math.round(s * 100) / 100);
}

export function useFitScale(ref: RefObject<HTMLElement>, g: PaperGeometry): number {
  const [scale, setScale] = useState(1);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const measure = () => setScale(fitScale(el.clientWidth, el.clientHeight, g));
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [ref, g]);
  return scale;
}
