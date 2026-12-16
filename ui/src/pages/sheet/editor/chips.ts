/**
 * Where the ↪ chips go (#87, §7 badges): a block that continues on another page gets a chip with that page's number. The
 * chip covers nothing the sheet prints: it sits just outside the paper's edge, in the editor's pane, beside its block (on
 * the nearer side) and level with the block's bottom edge, where the engine prints "continued on page N".
 *
 * Not in the page margin: the designs draw their border art there (the Borealis frame's inner edge is 25-28 pt in from the
 * paper's edge and its corners reach further), which leaves about 14 pt beside the 42 pt grid margin, too narrow for a
 * chip at any zoom (sheet-layouts tutorial, run 5: the chips sat on the frame at the right edge). Off the paper a chip
 * touches no border art, no block and no text, whatever the design. Each page keeps `CHIP_ROOM_PX` free on both sides
 * for them (`zoom.ts`, `editor.css`). Chips on the same side that would touch are stacked upwards.
 */
import { GRID_COLUMNS, GRID_ROWS, GUTTER_PT, type PaperGeometry } from "./geometry";
import type { PtRect } from "./printedRects";
import { PX_PER_PT } from "./zoom";

/** Room kept between a chip and the paper's edge, and between two stacked chips (pt). */
const CHIP_GAP_PT = 3;
/** The chip's largest size on the page (pt); `editor.css` caps `.le-chip-cont` at these. */
export const CHIP_MAX_W_PT = 34;
export const CHIP_MAX_H_PT = 13;
/** The chip's widest size on screen (px), its icon and a two-digit page; `editor.css` caps it there too. */
export const CHIP_MAX_W_PX = 36;

export interface ChipSpot {
  side: "left" | "right";
  /** The chip's top edge on the page (pt). */
  top: number;
  /** Its inner edge, the one facing the paper: the left one's right edge or the right one's left edge (pt from the paper's left). */
  edge: number;
}

/** The grid's right edge on this paper (pt). */
export function gridRight(g: PaperGeometry): number {
  return g.left + GRID_COLUMNS * g.colPitch - GUTTER_PT;
}

/** The grid's bottom edge on this paper (pt): the footer is printed under it. */
export function gridBottom(g: PaperGeometry): number {
  return g.top + GRID_ROWS * g.rowPitch - GUTTER_PT;
}

/** The chip of each continuing block (`continues`: block id -> its drawn rectangle), by block id. */
export function chipSpots(continues: ReadonlyMap<string, PtRect>, g: PaperGeometry): Map<string, ChipSpot> {
  const middle = (g.left + gridRight(g)) / 2;
  const wanted = [...continues].map(([id, r]) => ({
    id,
    side: (r.x + r.w / 2 < middle ? "left" : "right") as ChipSpot["side"],
    top: Math.min(gridBottom(g), r.y + r.h) - CHIP_MAX_H_PT,
  }));
  const out = new Map<string, ChipSpot>();
  for (const side of ["left", "right"] as const) {
    let free = Infinity;
    for (const w of wanted.filter((x) => x.side === side).sort((a, b) => b.top - a.top || a.id.localeCompare(b.id))) {
      const top = Math.min(w.top, free);
      free = top - CHIP_MAX_H_PT - CHIP_GAP_PT;
      out.set(w.id, { side, top, edge: side === "left" ? -CHIP_GAP_PT : g.width + CHIP_GAP_PT });
    }
  }
  return out;
}

/** The widest a chip and its gap to the paper are on screen at `scale` (px): what `CHIP_ROOM_PX` must hold. */
export function chipReachPx(scale: number): number {
  return Math.min(CHIP_MAX_W_PX, CHIP_MAX_W_PT * scale * PX_PER_PT) + CHIP_GAP_PT * scale * PX_PER_PT;
}

/** The largest box a chip can take at `spot` (pt), for checks: it lies wholly off the paper. */
export function chipBox(spot: ChipSpot): PtRect {
  const x = spot.side === "left" ? spot.edge - CHIP_MAX_W_PT : spot.edge;
  return { x, y: spot.top, w: CHIP_MAX_W_PT, h: CHIP_MAX_H_PT };
}
