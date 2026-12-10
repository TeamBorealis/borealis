/**
 * Dragging a new block from the palette onto the page (§11.1): a chip follows the pointer, the ghost outline shows where
 * the block lands at its comfortable size, a plain click adds it at the first free spot.
 */
import { type PointerEvent as ReactPointerEvent, type RefObject, useCallback, useEffect, useRef, useState } from "react";
import type { LayoutBlock } from "../../../api/contract";
import { refusedGhostText } from "./announce";
import { newBlockSpot } from "./dragPlan";
import type { CellRect, PaperGeometry } from "./geometry";
import { pagePoint, type Ghost } from "./useBlockDrag";

/** Pointer travel in px before a press on a palette item becomes a drag. */
const SLOP_PX = 4;

export function useNewBlockDrag(opts: {
  blocks: readonly LayoutBlock[];
  geometry: PaperGeometry;
  pageRef: RefObject<HTMLDivElement>;
  sizeOf(kind: string): { w: number; h: number };
  name(kind: string): string;
  add(kind: string, at?: CellRect): void;
  refuse(message: string): void;
}) {
  const [chip, setChip] = useState<{ x: number; y: number; name: string } | null>(null);
  const [ghosts, setGhosts] = useState<Ghost[]>([]);
  const drag = useRef<{ kind: string; sx: number; sy: number; moved: boolean; spot: { rect: CellRect; ok: boolean } | null } | null>(null);
  const live = useRef(opts);
  live.current = opts;

  const finish = useCallback((commit: boolean) => {
    const d = drag.current;
    drag.current = null;
    setChip(null);
    setGhosts([]);
    if (!d || !commit) return;
    const o = live.current;
    if (!d.moved) o.add(d.kind);
    else if (d.spot?.ok) o.add(d.kind, d.spot.rect);
    else if (d.spot) o.refuse("Cannot place the block there.");
  }, []);

  useEffect(() => {
    const move = (e: PointerEvent) => {
      const d = drag.current;
      if (!d) return;
      if (Math.abs(e.clientX - d.sx) + Math.abs(e.clientY - d.sy) > SLOP_PX) d.moved = true;
      if (!d.moved) return;
      const o = live.current;
      setChip({ x: e.clientX + 12, y: e.clientY + 10, name: o.name(d.kind) });
      const page = o.pageRef.current;
      const r = page?.getBoundingClientRect();
      if (!page || !r || e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) {
        d.spot = null;
        setGhosts([]);
        return;
      }
      const { rect, check } = newBlockSpot(o.blocks, o.geometry, pagePoint(page, o.geometry, e.clientX, e.clientY), o.sizeOf(d.kind));
      d.spot = { rect, ok: check.ok };
      setGhosts([check.ok
        ? { key: "new", rect, tone: "ok", label: `${rect.w} × ${rect.h}` }
        : { key: "new", rect, tone: "bad", label: refusedGhostText(check.reason, check.other ? o.name(check.other.kind) : undefined, false) }]);
    };
    const up = () => finish(true);
    const key = (e: KeyboardEvent) => { if (e.key === "Escape" && drag.current) { e.preventDefault(); finish(false); } };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", up);
    window.addEventListener("keydown", key, true);
    return () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", up);
      window.removeEventListener("keydown", key, true);
    };
  }, [finish]);

  const start = useCallback((e: ReactPointerEvent<HTMLButtonElement>, kind: string) => {
    if (e.button !== 0) return;
    e.preventDefault();
    drag.current = { kind, sx: e.clientX, sy: e.clientY, moved: false, spot: null };
  }, []);

  return { chip, ghosts, start };
}
