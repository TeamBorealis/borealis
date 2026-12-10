import { describe, expect, test } from "vitest";
import type { LayoutBlock } from "../../../api/contract";
import {
  cellAt, cellOnGrid, cellRectPt, checkRect, containsCell, firstFree, hits, inGrid, movedRect, neighbour, paperGeometry,
  readingOrder, resizedRect, sameRect,
} from "./geometry";

const blk = (id: string, x: number, y: number, w: number, h: number, kind = id): LayoutBlock => ({ id, kind, x, y, w, h });

describe("paper geometry (§5)", () => {
  test("Letter: 44.5 pt columns and 12 pt rows; a block is w x 44.5 - 6 by h x 12 - 6", () => {
    const g = paperGeometry("letter");
    expect([g.width, g.height, g.colPitch, g.rowPitch]).toEqual([612, 792, 44.5, 12]);
    expect(cellRectPt(g, { x: 0, y: 0, w: 12, h: 58 })).toEqual({ x: 42, y: 40, w: 528, h: 690 });
    expect(cellRectPt(g, { x: 2, y: 3, w: 1, h: 1 })).toEqual({ x: 131, y: 76, w: 38.5, h: 6 });
  });

  test("A4: narrower columns and 13 pt rows ending at 553 and 794", () => {
    const g = paperGeometry("a4");
    expect([g.width, g.height, g.rowPitch]).toEqual([595, 842, 13]);
    expect(g.colPitch).toBeCloseTo(43.083, 2);
    const r = cellRectPt(g, { x: 0, y: 0, w: 12, h: 58 });
    expect(r.x + r.w).toBeCloseTo(553, 5);
    expect(r.y + r.h + 6).toBeCloseTo(794, 5);
  });

  test("cellAt finds the cell under a point, and cells off the grid are reported", () => {
    const g = paperGeometry("letter");
    expect(cellAt(g, 42, 40)).toEqual({ x: 0, y: 0 });
    expect(cellAt(g, 42 + 44.5 * 4 + 1, 40 + 12 * 11 + 1)).toEqual({ x: 4, y: 11 });
    expect(cellOnGrid(cellAt(g, 10, 10))).toBe(false);
    expect(cellOnGrid({ x: 11, y: 57 })).toBe(true);
    expect(cellOnGrid({ x: 12, y: 0 })).toBe(false);
  });
});

describe("rect rules", () => {
  const blocks = [blk("a", 0, 0, 4, 4), blk("vitals", 6, 0, 6, 6)];

  test("inside the grid, the 2 x 2 floor, no overlap", () => {
    expect(checkRect(blocks, { x: 0, y: 10, w: 2, h: 2 })).toEqual({ ok: true });
    expect(checkRect(blocks, { x: 11, y: 0, w: 2, h: 2 })).toMatchObject({ ok: false, reason: "outside" });
    expect(checkRect(blocks, { x: 0, y: 10, w: 1, h: 4 })).toMatchObject({ ok: false, reason: "floor" });
    expect(checkRect(blocks, { x: 3, y: 0, w: 4, h: 2 })).toMatchObject({ ok: false, reason: "overlap", other: { id: "a" } });
    expect(checkRect(blocks, { x: 0, y: 0, w: 5, h: 4 }, "a")).toEqual({ ok: true });
  });

  test("helpers", () => {
    expect(inGrid({ x: 0, y: 56, w: 12, h: 2 })).toBe(true);
    expect(inGrid({ x: -1, y: 0, w: 2, h: 2 })).toBe(false);
    expect(hits({ x: 0, y: 0, w: 2, h: 2 }, { x: 2, y: 0, w: 2, h: 2 })).toBe(false);
    expect(containsCell({ x: 1, y: 1, w: 2, h: 2 }, { x: 2, y: 2 })).toBe(true);
    expect(sameRect({ x: 1, y: 1, w: 2, h: 2 }, { x: 1, y: 1, w: 2, h: 3 })).toBe(false);
  });

  test("first free spot scans rows, then columns", () => {
    expect(firstFree(blocks, 2, 2)).toEqual({ x: 4, y: 0, w: 2, h: 2 });
    expect(firstFree(blocks, 6, 2)).toEqual({ x: 0, y: 4, w: 6, h: 2 });
    expect(firstFree([blk("full", 0, 0, 12, 58)], 2, 2)).toBeNull();
  });

  test("moved and resized rects snap to whole cells", () => {
    const g = paperGeometry("letter");
    expect(movedRect(g, { x: 2, y: 2, w: 3, h: 3 }, 44.5 * 1.6, -12 * 1.4)).toEqual({ x: 4, y: 1, w: 3, h: 3 });
    expect(resizedRect(g, { x: 2, y: 2, w: 3, h: 3 }, "e", 50, 50)).toEqual({ x: 2, y: 2, w: 4, h: 3 });
    expect(resizedRect(g, { x: 2, y: 2, w: 3, h: 3 }, "s", 50, 50)).toEqual({ x: 2, y: 2, w: 3, h: 7 });
    expect(resizedRect(g, { x: 2, y: 2, w: 3, h: 3 }, "se", -50, 24)).toEqual({ x: 2, y: 2, w: 2, h: 5 });
  });
});

describe("Alt+arrow neighbour (§11.2.7)", () => {
  const me = blk("me", 4, 10, 4, 4);
  test("nearest gap wins; candidates must overlap on the other axis", () => {
    const far = blk("far", 10, 10, 2, 4);
    const near = blk("near", 8, 12, 2, 6);
    const above = blk("above", 9, 0, 3, 4); // right of me but no vertical overlap
    expect(neighbour([me, far, near, above], me, 1, 0)?.id).toBe("near");
  });

  test("equal gaps: the largest overlap wins", () => {
    const small = blk("small", 4, 14, 1, 2);
    const big = blk("big", 5, 14, 3, 2);
    expect(neighbour([me, small, big], me, 0, 1)?.id).toBe("big");
  });

  test("blocks partly beside the edge are not candidates; none gives undefined", () => {
    const partly = blk("partly", 2, 6, 4, 5); // overlaps rows of me, so not fully above
    expect(neighbour([me, partly], me, 0, -1)).toBeUndefined();
    expect(neighbour([me], me, -1, 0)).toBeUndefined();
    expect(neighbour([me, blk("left", 0, 11, 2, 2)], me, -1, 0)?.id).toBe("left");
  });
});

describe("reading order (§7.1, §15)", () => {
  const bs = [blk("c", 0, 10, 2, 2), blk("a", 6, 0, 2, 2), blk("b", 0, 0, 2, 2)];
  test("top, then start edge", () => {
    expect(readingOrder(bs).map((b) => b.id)).toEqual(["b", "a", "c"]);
  });
  test("an explicit order wins; blocks it misses follow in position order", () => {
    expect(readingOrder(bs, ["c", "a"]).map((b) => b.id)).toEqual(["c", "a", "b"]);
  });
});
