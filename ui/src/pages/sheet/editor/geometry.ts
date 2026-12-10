/**
 * Grid maths of the layout editor (spec §5): one 12 x 58 grid on both papers, mirroring
 * `borealis_sheet::sheet_layout::GridGeometry`. The grid is a model only; it is never drawn.
 */
import type { LayoutBlock, SheetPaper } from "../../../api/contract";

export const GRID_COLUMNS = 12;
export const GRID_ROWS = 58;
/** Structural floor of every block (§6). */
export const BLOCK_FLOOR = 2;
export const GUTTER_PT = 6;

const GRID_LEFT = 42;
const GRID_TOP = 40;

/** A rectangle in whole grid cells. */
export interface CellRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface PaperGeometry {
  /** Page size in points. */
  width: number;
  height: number;
  left: number;
  top: number;
  colPitch: number;
  rowPitch: number;
}

/** The grid placed on a paper size (Letter: 44.5 x 12 pt pitch; A4: about 43.1 x 13 pt). */
export function paperGeometry(paper: SheetPaper): PaperGeometry {
  const a4 = paper === "a4";
  const right = a4 ? 553 : 570;
  const bottom = a4 ? 794 : 736;
  return {
    width: a4 ? 595 : 612,
    height: a4 ? 842 : 792,
    left: GRID_LEFT,
    top: GRID_TOP,
    colPitch: (right - GRID_LEFT + GUTTER_PT) / GRID_COLUMNS,
    rowPitch: (bottom - GRID_TOP) / GRID_ROWS,
  };
}

/** A block's rectangle on the page in points. */
export function cellRectPt(g: PaperGeometry, r: CellRect): { x: number; y: number; w: number; h: number } {
  return {
    x: g.left + r.x * g.colPitch,
    y: g.top + r.y * g.rowPitch,
    w: r.w * g.colPitch - GUTTER_PT,
    h: r.h * g.rowPitch - GUTTER_PT,
  };
}

/** The cell under a page point (in points); may lie outside the grid. */
export function cellAt(g: PaperGeometry, px: number, py: number): { x: number; y: number } {
  return { x: Math.floor((px - g.left) / g.colPitch), y: Math.floor((py - g.top) / g.rowPitch) };
}

/** Whether a cell lies on the grid. */
export function cellOnGrid(c: { x: number; y: number }): boolean {
  return c.x >= 0 && c.y >= 0 && c.x < GRID_COLUMNS && c.y < GRID_ROWS;
}

export function rectOf(b: CellRect): CellRect {
  return { x: b.x, y: b.y, w: b.w, h: b.h };
}

export function sameRect(a: CellRect, b: CellRect): boolean {
  return a.x === b.x && a.y === b.y && a.w === b.w && a.h === b.h;
}

export function inGrid(r: CellRect): boolean {
  return r.x >= 0 && r.y >= 0 && r.x + r.w <= GRID_COLUMNS && r.y + r.h <= GRID_ROWS;
}

export function hits(a: CellRect, b: CellRect): boolean {
  return a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
}

export function containsCell(b: CellRect, c: { x: number; y: number }): boolean {
  return c.x >= b.x && c.x < b.x + b.w && c.y >= b.y && c.y < b.y + b.h;
}

/** The first block (other than `ignore`) that overlaps `r`. */
export function overlapping(blocks: readonly LayoutBlock[], r: CellRect, ignore?: string | null): LayoutBlock | undefined {
  return blocks.find((b) => b.id !== ignore && hits(b, r));
}

export type RectCheck =
  | { ok: true }
  | { ok: false; reason: "outside" | "floor" | "overlap"; other?: LayoutBlock };

/** Whether a block may take `r` on a page: inside the grid, at least the 2 x 2 floor, overlapping nothing. */
export function checkRect(blocks: readonly LayoutBlock[], r: CellRect, ignore?: string | null): RectCheck {
  if (!inGrid(r)) return { ok: false, reason: "outside" };
  if (r.w < BLOCK_FLOOR || r.h < BLOCK_FLOOR) return { ok: false, reason: "floor" };
  const other = overlapping(blocks, r, ignore);
  return other ? { ok: false, reason: "overlap", other } : { ok: true };
}

/** The first free spot of `w` x `h` cells, scanning rows top to bottom, then columns (§11.1 "add at the first free spot"). */
export function firstFree(blocks: readonly LayoutBlock[], w: number, h: number): CellRect | null {
  for (let y = 0; y + h <= GRID_ROWS; y++) {
    for (let x = 0; x + w <= GRID_COLUMNS; x++) {
      const r = { x, y, w, h };
      if (!overlapping(blocks, r)) return r;
    }
  }
  return null;
}

/** The candidate rectangle while moving a block by a pointer delta in points. */
export function movedRect(g: PaperGeometry, orig: CellRect, dxPt: number, dyPt: number): CellRect {
  return { ...orig, x: orig.x + Math.round(dxPt / g.colPitch), y: orig.y + Math.round(dyPt / g.rowPitch) };
}

export type ResizeHandle = "e" | "s" | "se";

/** The candidate rectangle while resizing from the end, bottom or corner handle. */
export function resizedRect(g: PaperGeometry, orig: CellRect, handle: ResizeHandle, dxPt: number, dyPt: number): CellRect {
  const w = handle === "s" ? orig.w : orig.w + Math.round(dxPt / g.colPitch);
  const h = handle === "e" ? orig.h : orig.h + Math.round(dyPt / g.rowPitch);
  return { ...orig, w, h };
}

/**
 * The nearest neighbour of `b` in a direction (§11.2.7): candidates lie fully beyond the block's edge and overlap it on the
 * other axis; the nearest gap wins, then the largest overlap.
 */
export function neighbour(blocks: readonly LayoutBlock[], b: CellRect & { id: string }, dx: number, dy: number): LayoutBlock | undefined {
  const span = (a1: number, a2: number, b1: number, b2: number) => Math.min(a2, b2) - Math.max(a1, b1);
  const gapOf = (x: CellRect): number => {
    if (dx > 0) return x.x - (b.x + b.w);
    if (dx < 0) return b.x - (x.x + x.w);
    if (dy > 0) return x.y - (b.y + b.h);
    return b.y - (x.y + x.h);
  };
  return blocks
    .filter((x) => x.id !== b.id)
    .map((x) => ({ x, gap: gapOf(x), ov: dx !== 0 ? span(b.y, b.y + b.h, x.y, x.y + x.h) : span(b.x, b.x + b.w, x.x, x.x + x.w) }))
    .filter((c) => c.gap >= 0 && c.ov > 0)
    .sort((p, q) => p.gap - q.gap || q.ov - p.ov)[0]?.x;
}

/** Blocks in reading order: the page's explicit order, else top edge, then start edge (§7.1). */
export function readingOrder(blocks: readonly LayoutBlock[], order?: readonly string[]): LayoutBlock[] {
  const byPos = [...blocks].sort((a, b) => a.y - b.y || a.x - b.x);
  if (!order || order.length === 0) return byPos;
  const rank = new Map(order.map((id, i) => [id, i]));
  return byPos
    .map((b, i) => ({ b, i }))
    .sort((p, q) => (rank.get(p.b.id) ?? order.length + p.i) - (rank.get(q.b.id) ?? order.length + q.i))
    .map((x) => x.b);
}
