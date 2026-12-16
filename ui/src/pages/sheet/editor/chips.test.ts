import { describe, expect, it } from "vitest";
import { chipBox, chipSpots, gridBottom, gridRight } from "./chips";
import { cellRectPt, paperGeometry, type CellRect } from "./geometry";
import type { PtRect } from "./printedRects";

// The Borealis 2024 page 1 as the sheet-layouts tutorial left it: Notes 8 x 5 at the bottom, Attacks swapped into it.
const PAGE_1: Record<string, CellRect> = {
  header: { x: 0, y: 0, w: 12, h: 5 },
  abilities: { x: 0, y: 5, w: 4, h: 53 },
  vitals: { x: 4, y: 5, w: 8, h: 7 },
  stats: { x: 4, y: 12, w: 8, h: 3 },
  notes: { x: 4, y: 15, w: 8, h: 10 },
  senses: { x: 4, y: 25, w: 8, h: 5 },
  proficiencies: { x: 4, y: 30, w: 8, h: 7 },
  conditions: { x: 4, y: 37, w: 8, h: 6 },
  uses: { x: 4, y: 43, w: 8, h: 6 },
  attacks: { x: 4, y: 53, w: 8, h: 5 },
};
// Three columns side by side, all ending on the same row (the worst case for chips on one side).
const COLUMNS: Record<string, CellRect> = {
  left: { x: 0, y: 0, w: 4, h: 58 },
  middle: { x: 4, y: 0, w: 4, h: 58 },
  right: { x: 8, y: 0, w: 4, h: 58 },
};

const overlaps = (a: PtRect, b: PtRect) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

describe("↪ chips (never over sheet text)", () => {
  for (const paper of ["letter", "a4"] as const) {
    for (const [name, cells] of [["tutorial page 1", PAGE_1], ["three columns", COLUMNS]] as const) {
      it(`${name}, ${paper}: every chip lies in a page margin, clear of every block and of each other`, () => {
        const g = paperGeometry(paper);
        const rects = new Map(Object.entries(cells).map(([id, c]) => [id, cellRectPt(g, c)]));
        const spots = chipSpots(rects, g);
        expect([...spots.keys()].sort()).toEqual(Object.keys(cells).sort());
        const boxes = [...spots].map(([id, s]) => [id, chipBox(s)] as const);
        for (const [id, box] of boxes) {
          expect(box.x >= 0 && box.x + box.w <= g.width, `${id} on the paper`).toBe(true);
          expect(box.y >= g.top && box.y + box.h <= gridBottom(g), `${id} beside the grid, clear of the footer`).toBe(true);
          expect(box.x + box.w <= g.left || box.x >= gridRight(g), `${id} in a margin`).toBe(true);
          for (const [other, r] of rects) expect(overlaps(box, r), `${id}'s chip over ${other}`).toBe(false);
          for (const [other, b] of boxes) if (other !== id) expect(overlaps(box, b), `${id}'s chip over ${other}'s`).toBe(false);
        }
      });
    }
  }

  it("puts a chip beside its block, level with its bottom edge, on the nearer side", () => {
    const g = paperGeometry("letter");
    const uses = cellRectPt(g, PAGE_1.uses!);
    const abilities = cellRectPt(g, PAGE_1.abilities!);
    const spots = chipSpots(new Map([["uses", uses], ["abilities", abilities]]), g);
    expect(spots.get("uses")).toMatchObject({ side: "right" });
    expect(spots.get("abilities")).toMatchObject({ side: "left" });
    const box = chipBox(spots.get("uses")!);
    expect(box.y + box.h).toBeCloseTo(uses.y + uses.h, 5);
  });

  it("changes nothing it is given", () => {
    const g = paperGeometry("a4");
    const rects = new Map([["a", { x: 300, y: 700, w: 100, h: 40 }]]);
    const copy = structuredClone([...rects]);
    chipSpots(rects, g);
    expect([...rects]).toEqual(copy);
  });
});
