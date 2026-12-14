/**
 * Where the editor draws each block (#87, spec §7 rule 12): at the rectangle the engine printed it in. Flexible edges
 * (`"flex": true`, Compact) move the edge between two blocks by whole rows per character, so a block can print taller or
 * shorter than its grid cells. Outlines, hover, selection, handles, the bar and the swap targets follow the printed
 * rectangle; moving, resizing and swapping still edit the cells, and the next preview redraws the rectangle.
 *
 * A preview answers for the layout it was composed for. While a newer one is on its way after an edit that moved,
 * resized, added or removed a block on a page (or after a paper change), that page draws its blocks at their cells:
 * cells never overlap, and an old printed rectangle could.
 */
import type { BlockReport, LayoutBlock, LayoutPage, SheetLayout, SheetPaper } from "../../../api/contract";
import { cellRectPt, GUTTER_PT, type PaperGeometry } from "./geometry";

/** A rectangle on the page in points. */
export interface PtRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** The layout and paper a preview was composed for. */
export interface ComposedFor {
  layout: SheetLayout;
  paper: SheetPaper;
}

const cellsKey = (blocks: readonly LayoutBlock[]): string =>
  blocks.map((b) => `${b.id}:${b.x},${b.y},${b.w},${b.h}`).sort().join(";");

/** Whether the preview's printed rectangles still answer for this page: same paper, same blocks in the same cells. */
export function printedRectsHold(composed: ComposedFor | null, page: LayoutPage, paper: SheetPaper): boolean {
  if (!composed || composed.paper !== paper) return false;
  const then = composed.layout.pages.find((p) => p.id === page.id);
  return !!then && cellsKey(then.blocks) === cellsKey(page.blocks);
}

/** The rectangle to draw each block of a page at, by block id: its printed rectangle when that holds, else its cells. */
export function drawnRects(
  page: LayoutPage | null | undefined,
  geometry: PaperGeometry,
  paper: SheetPaper,
  reports: ReadonlyMap<string, BlockReport>,
  composed: ComposedFor | null,
): Map<string, PtRect> {
  if (!page) return new Map();
  const holds = printedRectsHold(composed, page, paper);
  return new Map(page.blocks.map((b) => [b.id, (holds && reports.get(b.id)?.rect) || cellRectPt(geometry, b)]));
}

/**
 * Whether a page point lies on a drawn block: inside its rectangle or the gutter after it (the area of its cells when it
 * prints at its cells, so the pointer over a gutter still points at the block before it, as it did on the grid).
 */
export function pointOn(r: PtRect, pt: { x: number; y: number }): boolean {
  return pt.x >= r.x && pt.x < r.x + r.w + GUTTER_PT && pt.y >= r.y && pt.y < r.y + r.h + GUTTER_PT;
}
