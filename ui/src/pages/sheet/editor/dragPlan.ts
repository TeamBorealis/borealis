/**
 * What a pointer drag means at each moment (spec §11.2.1, §11.3): over the drop target that removes (`overPalette`: since the
 * §11 redesign the editor's left column, which replaced the palette) = delete; the pointer over another
 * block = swap with that block (the block the POINTER is over decides, never ghost overlap: the block as it is drawn, its
 * printed rectangle, see `printedRects.ts`); over empty cells = move, refused when the ghost would partly overlap another
 * block. Resizing never swaps. Moves and resizes are in cells.
 */
import type { LayoutBlock } from "../../../api/contract";
import { cellAt, cellRectPt, checkRect, movedRect, resizedRect, type CellRect, type PaperGeometry, type RectCheck, type ResizeHandle } from "./geometry";
import { pointOn, type PtRect } from "./printedRects";

export type DragIntent =
  | { type: "idle" }
  | { type: "delete" }
  | { type: "swap"; target: LayoutBlock }
  | { type: "place"; rect: CellRect; check: RectCheck };

export interface DragInput {
  blocks: readonly LayoutBlock[];
  geometry: PaperGeometry;
  dragged: LayoutBlock;
  /** "move", or the resize handle. */
  mode: "move" | ResizeHandle;
  /** Pointer at the start and now, in page points. */
  start: { x: number; y: number };
  now: { x: number; y: number };
  overPalette: boolean;
  /** Where the page's blocks are drawn, by id (absent: at their cells). */
  rects?: ReadonlyMap<string, PtRect>;
}

/** Pointer travel (in points) before a press becomes a drag. */
export const DRAG_SLOP_PT = 2;

export function hasMoved(start: { x: number; y: number }, now: { x: number; y: number }): boolean {
  return Math.abs(now.x - start.x) + Math.abs(now.y - start.y) > DRAG_SLOP_PT;
}

export function dragIntent(d: DragInput): DragIntent {
  if (!hasMoved(d.start, d.now)) return { type: "idle" };
  const dx = d.now.x - d.start.x;
  const dy = d.now.y - d.start.y;
  if (d.mode !== "move") {
    const rect = resizedRect(d.geometry, d.dragged, d.mode, dx, dy);
    return { type: "place", rect, check: checkRect(d.blocks, rect, d.dragged.id) };
  }
  if (d.overPalette) return { type: "delete" };
  const drawn = (b: LayoutBlock): PtRect => d.rects?.get(b.id) ?? cellRectPt(d.geometry, b);
  const target = d.blocks.find((b) => b.id !== d.dragged.id && pointOn(drawn(b), d.now));
  if (target) return { type: "swap", target };
  const rect = movedRect(d.geometry, d.dragged, dx, dy);
  return { type: "place", rect, check: checkRect(d.blocks, rect, d.dragged.id) };
}

/** Where a new block dragged from the palette would land: its comfortable size with the pointer's cell as its corner. */
export function newBlockSpot(blocks: readonly LayoutBlock[], g: PaperGeometry, pt: { x: number; y: number }, size: { w: number; h: number }): { rect: CellRect; check: RectCheck } {
  const c = cellAt(g, pt.x, pt.y);
  const rect = { x: c.x, y: c.y, w: size.w, h: size.h };
  return { rect, check: checkRect(blocks, rect) };
}
