/**
 * Where the ↪ chips go (#87, §7 badges): a block that continues on another page gets a chip with that page's number. The
 * chip never covers sheet text, so it sits in the page margin beside the block (the side nearer to it), level with the
 * block's bottom edge, where the engine prints "continued on page N". Every text a block prints lies inside its printed
 * rectangle (the engine's own tests hold it there) and the margins hold no block, so a chip in a margin covers no text.
 * Chips on the same side that would touch are stacked upwards, so none reaches the footer under the grid.
 */
import { GRID_COLUMNS, GRID_ROWS, GUTTER_PT, type PaperGeometry } from "./geometry";
import type { PtRect } from "./printedRects";

/** Room kept between a chip and the grid, and between two stacked chips (pt). */
const CHIP_GAP_PT = 3;
/** The chip's largest size on the page (pt); `editor.css` caps `.le-chip-cont` at these. */
export const CHIP_MAX_W_PT = 34;
export const CHIP_MAX_H_PT = 13;

export interface ChipSpot {
  side: "left" | "right";
  /** The chip's top edge on the page (pt). */
  top: number;
  /** Its inner edge: the left one's right edge or the right one's left edge (pt from the page's left). */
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
  const right = gridRight(g);
  const middle = (g.left + right) / 2;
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
      out.set(w.id, { side, top, edge: side === "left" ? g.left - CHIP_GAP_PT : right + CHIP_GAP_PT });
    }
  }
  return out;
}

/** The largest box a chip can take at `spot` (pt), for checks: it lies wholly in the margin. */
export function chipBox(spot: ChipSpot): PtRect {
  const x = spot.side === "left" ? spot.edge - CHIP_MAX_W_PT : spot.edge;
  return { x, y: spot.top, w: CHIP_MAX_W_PT, h: CHIP_MAX_H_PT };
}
