/**
 * Dragging a new block from the Add block list onto a page (§11 redesign): a chip follows the pointer, the ghost outline
 * shows where the block lands at its comfortable size on the page under the pointer, a plain click adds it at the first
 * free spot of the current page.
 */
import { type PointerEvent as ReactPointerEvent, useCallback, useEffect, useRef, useState } from "react";
import type { LayoutBlock } from "../../../api/contract";
import { refusedGhostText } from "./announce";
import { newBlockSpot } from "./dragPlan";
import type { CellRect, PaperGeometry } from "./geometry";
import { pagePoint, type Ghost } from "./useBlockDrag";

/** Pointer travel in px before a press on a list item becomes a drag. */
const SLOP_PX = 4;

export interface PageHit {
  /** The layout page index. */
  index: number;
  el: HTMLElement;
}

export interface NewBlockDragOptions {
  geometry: PaperGeometry;
  /** The designed page under a point, if any. */
  pageAt(clientX: number, clientY: number): PageHit | null;
  blocksOf(page: number): readonly LayoutBlock[];
  sizeOf(kind: string): { w: number; h: number };
  name(kind: string): string;
  /** Add a block: at `at` on `page`, or (a click) at the first free spot of the current page. */
  add(kind: string, at?: CellRect, page?: number): void;
  refuse(message: string): void;
  /** The drag left the list (it may close to show the page). */
  onDragging?(): void;
}

interface NewDrag {
  kind: string;
  sx: number;
  sy: number;
  moved: boolean;
  spot: { rect: CellRect; ok: boolean; page: number } | null;
}

export function useNewBlockDrag(opts: NewBlockDragOptions) {
  const [chip, setChip] = useState<{ x: number; y: number; name: string } | null>(null);
  const [ghosts, setGhosts] = useState<Ghost[]>([]);
  const [ghostPage, setGhostPage] = useState<number | null>(null);
  const drag = useRef<NewDrag | null>(null);
  const live = useRef(opts);
  live.current = opts;

  const finish = useCallback((commit: boolean) => {
    const d = drag.current;
    drag.current = null;
    setChip(null);
    setGhosts([]);
    setGhostPage(null);
    if (!d || !commit) return;
    const o = live.current;
    if (!d.moved) o.add(d.kind);
    else if (d.spot?.ok) o.add(d.kind, d.spot.rect, d.spot.page);
    else if (d.spot) o.refuse("Cannot place the block there.");
  }, []);

  useEffect(() => {
    const move = (e: PointerEvent) => {
      const d = drag.current;
      if (!d) return;
      const o = live.current;
      if (!d.moved && Math.abs(e.clientX - d.sx) + Math.abs(e.clientY - d.sy) > SLOP_PX) { d.moved = true; o.onDragging?.(); }
      if (!d.moved) return;
      setChip({ x: e.clientX + 12, y: e.clientY + 10, name: o.name(d.kind) });
      const hit = o.pageAt(e.clientX, e.clientY);
      if (!hit) {
        d.spot = null;
        setGhosts([]);
        setGhostPage(null);
        return;
      }
      const { rect, check } = newBlockSpot(o.blocksOf(hit.index), o.geometry, pagePoint(hit.el, o.geometry, e.clientX, e.clientY), o.sizeOf(d.kind));
      d.spot = { rect, ok: check.ok, page: hit.index };
      setGhostPage(hit.index);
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

  const start = useCallback((e: ReactPointerEvent<HTMLElement>, kind: string) => {
    if (e.button !== 0) return;
    e.preventDefault();
    drag.current = { kind, sx: e.clientX, sy: e.clientY, moved: false, spot: null };
  }, []);

  return { chip, ghosts, ghostPage, start };
}
