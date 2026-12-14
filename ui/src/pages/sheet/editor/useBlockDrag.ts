/**
 * Pointer dragging of blocks on the canvas (§11.2, §11.3): move with the ghost outline as the only guide, swap when the
 * pointer is over another block (gold and blue labelled ghosts), refuse partial overlaps with a hatched ghost and its
 * reason, delete over the left column (§11 redesign: it replaced the palette as the drop target), resize from the end /
 * bottom / corner handles. Escape cancels. A drag stays on the page it started on.
 */
import { type PointerEvent as ReactPointerEvent, type RefObject, useCallback, useEffect, useRef, useState } from "react";
import type { LayoutBlock, SwapOutcome } from "../../../api/contract";
import { refusedGhostText, swapGhostA, swapGhostB } from "./announce";
import { dragIntent, type DragIntent } from "./dragPlan";
import { rectOf, type CellRect, type PaperGeometry, type ResizeHandle } from "./geometry";
import type { PtRect } from "./printedRects";

export interface Ghost {
  key: string;
  rect: CellRect;
  /** Drawn here instead of at `rect` (a swap ghost covers the block as it printed). */
  at?: PtRect;
  tone: "ok" | "bad" | "swap" | "swap2";
  label: string;
}

export interface DragCallbacks {
  name(kind: string): string;
  /** The base text size of a block (for swap notes). */
  baseOf(block: LayoutBlock): number;
  select(id: string): void;
  swapPreview(a: string, b: string): Promise<SwapOutcome | null>;
  place(id: string, rect: CellRect, action: "move" | "resize"): void;
  refuse(message: string): void;
  swap(a: string, b: string, outcome: SwapOutcome | null): void;
  remove(id: string): void;
  /** "Drop here to remove <name>" while a block is over the left column. */
  deleteHint(name: string | null): void;
}

interface DragState {
  id: string;
  mode: "move" | ResizeHandle;
  start: { x: number; y: number };
  intent: DragIntent;
  swapFor: string | null;
  outcome: SwapOutcome | null;
  pointerId: number;
  /** The page element the drag started on. */
  pageEl: HTMLElement;
}

/** Page points under a pointer. */
export function pagePoint(el: HTMLElement, g: PaperGeometry, clientX: number, clientY: number): { x: number; y: number } {
  const r = el.getBoundingClientRect();
  return { x: ((clientX - r.left) / (r.width || 1)) * g.width, y: ((clientY - r.top) / (r.height || 1)) * g.height };
}

/** The element of a block on the page (ids come from files, so no selector is built from them). */
export function blockElement(page: HTMLElement | null, id: string | null): HTMLElement | null {
  if (!page || !id) return null;
  return [...page.querySelectorAll<HTMLElement>("[data-id]")].find((el) => el.dataset.id === id) ?? null;
}

function inside(el: HTMLElement | null, x: number, y: number): boolean {
  if (!el) return false;
  const r = el.getBoundingClientRect();
  return x >= r.left && x < r.right && y >= r.top && y < r.bottom;
}

export function useBlockDrag(opts: {
  blocks: readonly LayoutBlock[];
  geometry: PaperGeometry;
  /** Where the page's blocks are drawn (their printed rectangles), by id. */
  rects: ReadonlyMap<string, PtRect>;
  /** The element a block dropped on removes it (the editor's left column). */
  dropRef: RefObject<HTMLElement>;
  cb: DragCallbacks;
}) {
  const { blocks, geometry, rects, dropRef, cb } = opts;
  const [ghosts, setGhosts] = useState<Ghost[]>([]);
  const [dragging, setDragging] = useState<{ id: string; swapping: boolean } | null>(null);
  const drag = useRef<DragState | null>(null);
  const live = useRef({ blocks, geometry, rects, cb });
  live.current = { blocks, geometry, rects, cb };

  const ghostsFor = useCallback((d: DragState, dragged: LayoutBlock): Ghost[] => {
    const { cb: c, rects: drawn } = live.current;
    const i = d.intent;
    if (i.type === "place") {
      if (i.check.ok) return [{ key: "g", rect: i.rect, tone: "ok", label: `${i.rect.w} × ${i.rect.h}` }];
      const other = i.check.other ? c.name(i.check.other.kind) : undefined;
      return [{ key: "g", rect: i.rect, tone: "bad", label: refusedGhostText(i.check.reason, other, d.mode === "move") }];
    }
    if (i.type !== "swap") return [];
    const o = d.swapFor === i.target.id ? d.outcome : null;
    const aLabel = o ? swapGhostA(o) : `⇄ ${c.name(dragged.kind)}`;
    const bLabel = o ? swapGhostB(o) : c.name(i.target.kind);
    return [
      { key: "a", rect: rectOf(i.target), at: drawn.get(i.target.id), tone: "swap", label: aLabel },
      { key: "b", rect: rectOf(dragged), at: drawn.get(dragged.id), tone: "swap2", label: bLabel },
    ];
  }, []);

  const end = useCallback((cancelled: boolean, e?: PointerEvent) => {
    const d = drag.current;
    drag.current = null;
    setGhosts([]);
    setDragging(null);
    const el = blockElement(d?.pageEl ?? null, d?.id ?? null);
    if (el) el.style.transform = "";
    live.current.cb.deleteHint(null);
    if (!d || cancelled) return;
    if (e && el?.hasPointerCapture?.(d.pointerId)) el.releasePointerCapture(d.pointerId);
    const c = live.current.cb;
    const i = d.intent;
    if (i.type === "delete") c.remove(d.id);
    else if (i.type === "swap") c.swap(d.id, i.target.id, d.swapFor === i.target.id ? d.outcome : null);
    else if (i.type === "place") {
      const dragged = live.current.blocks.find((b) => b.id === d.id);
      if (i.check.ok) c.place(d.id, i.rect, d.mode === "move" ? "move" : "resize");
      else if (dragged) {
        const other = i.check.other ? c.name(i.check.other.kind) : undefined;
        c.refuse(i.check.reason === "overlap"
          ? `Cannot ${d.mode === "move" ? "move" : "resize"}: overlaps ${other}.${d.mode === "move" ? " Point at it to swap." : ""}`
          : `Cannot ${d.mode === "move" ? "move" : "resize"} ${c.name(dragged.kind)} there.`);
      }
    }
  }, []);

  const move = useCallback((e: PointerEvent) => {
    const d = drag.current;
    if (!d) return;
    const page = d.pageEl;
    const { blocks: bs, geometry: g, rects: drawn, cb: c } = live.current;
    const dragged = bs.find((b) => b.id === d.id);
    if (!dragged) return;
    const now = pagePoint(page, g, e.clientX, e.clientY);
    const overPalette = d.mode === "move" && inside(dropRef.current, e.clientX, e.clientY);
    d.intent = dragIntent({ blocks: bs, geometry: g, dragged, mode: d.mode, start: d.start, now, overPalette, rects: drawn });
    if (d.intent.type === "idle") return;
    const el = blockElement(page, d.id);
    if (el && d.mode === "move") el.style.transform = `translate(${now.x - d.start.x}pt, ${now.y - d.start.y}pt)`;
    c.deleteHint(d.intent.type === "delete" ? c.name(dragged.kind) : null);
    setDragging({ id: d.id, swapping: d.intent.type === "swap" });
    if (d.intent.type === "swap" && d.swapFor !== d.intent.target.id) {
      const target = d.intent.target.id;
      d.swapFor = target;
      d.outcome = null;
      void c.swapPreview(d.id, target).then((o) => {
        if (drag.current !== d || d.swapFor !== target) return;
        d.outcome = o;
        setGhosts(ghostsFor(d, dragged));
      });
    }
    setGhosts(ghostsFor(d, dragged));
  }, [ghostsFor, dropRef]);

  useEffect(() => {
    const up = (e: PointerEvent) => { if (drag.current) end(false, e); };
    const key = (e: KeyboardEvent) => { if (e.key === "Escape" && drag.current) { e.preventDefault(); e.stopPropagation(); end(true); } };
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
  }, [end, move]);

  const onPointerDown = useCallback((e: ReactPointerEvent<HTMLDivElement>, id: string, handle: string | null) => {
    const pageEl = e.currentTarget.closest<HTMLElement>(".le-page");
    if (e.button !== 0 || !pageEl) return;
    live.current.cb.select(id);
    const mode: DragState["mode"] = handle === "e" || handle === "s" || handle === "se" ? handle : "move";
    try { e.currentTarget.setPointerCapture?.(e.pointerId); } catch { /* jsdom / released pointer */ }
    drag.current = { id, mode, start: pagePoint(pageEl, live.current.geometry, e.clientX, e.clientY), intent: { type: "idle" }, swapFor: null, outcome: null, pointerId: e.pointerId, pageEl };
  }, []);

  return { ghosts, dragging, onPointerDown, cancel: () => end(true) };
}
