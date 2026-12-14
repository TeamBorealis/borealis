import { describe, expect, test } from "vitest";
import type { BlockReport, SheetLayout } from "../../../api/contract";
import { flexBlocks, mockComposePreview } from "../../../api/mock/sheet-engine-mock";
import { builtinLayout } from "../../../api/mock/sheet-layouts";
import { dragIntent } from "./dragPlan";
import { blk, makeLayout } from "./__fixtures__/layout";
import { cellRectPt, paperGeometry } from "./geometry";
import { setRect } from "./layoutOps";
import { drawnRects, pointOn, printedRectsHold } from "./printedRects";

// #87, spec §7 rule 12: flexible edges move Compact's blocks off their cells by whole rows, so the editor draws each block
// at the rectangle the engine's report says it printed in, while every edit still changes the cells.

const g = paperGeometry("letter");
/** Two flexible blocks, one above the other: the engine moved the edge between them 3 rows down. */
const top = blk("a", "attacks", 0, 10, 6, 8, { options: { flex: true } });
const bottom = blk("b", "features", 0, 18, 6, 12, { options: { flex: true } });
const layout = makeLayout([top, bottom]);
const report = (blockId: string, cells: { x: number; y: number; w: number; h: number }): BlockReport => ({
  page: 1, pageId: "p1", blockId, name: blockId, rect: cellRectPt(g, cells), arrangement: "", fittedSize: 7.5, placed: 0,
  overflow: 0, continuesOn: null, printedWholeOn: null, warnings: [],
});
const reports = new Map([
  ["a", report("a", { x: 0, y: 10, w: 6, h: 11 })],
  ["b", report("b", { x: 0, y: 21, w: 6, h: 9 })],
]);
const withCells = (l: SheetLayout, id: string, cells: { x?: number; y?: number; w?: number; h?: number }): SheetLayout => ({
  ...l, pages: l.pages.map((p) => ({ ...p, blocks: p.blocks.map((b) => (b.id === id ? { ...b, ...cells } : b)) })),
});

describe("outlines from the report (§7 rule 12)", () => {
  test("a flexed block is drawn at its printed rectangle, not its cells", () => {
    const rects = drawnRects(layout.pages[0], g, "letter", reports, { layout, paper: "letter" });
    expect(rects.get("a")).toEqual(cellRectPt(g, { x: 0, y: 10, w: 6, h: 11 }));
    expect(rects.get("b")).toEqual(cellRectPt(g, { x: 0, y: 21, w: 6, h: 9 }));
    expect(rects.get("a")).not.toEqual(cellRectPt(g, top));
  });

  test("a block without a report is drawn at its cells", () => {
    const rects = drawnRects(layout.pages[0], g, "letter", new Map([["a", reports.get("a")!]]), { layout, paper: "letter" });
    expect(rects.get("b")).toEqual(cellRectPt(g, bottom));
  });

  test("after an edit moves a block, its page draws at the cells until the new preview arrives", () => {
    const moved = withCells(layout, "b", { h: 10 });
    expect(printedRectsHold({ layout, paper: "letter" }, moved.pages[0]!, "letter")).toBe(false);
    const rects = drawnRects(moved.pages[0], g, "letter", reports, { layout, paper: "letter" });
    expect(rects.get("a")).toEqual(cellRectPt(g, top));
    expect(rects.get("b")).toEqual(cellRectPt(g, { ...bottom, h: 10 }));
    // The new preview, composed for the moved layout, is drawn again.
    expect(drawnRects(moved.pages[0], g, "letter", reports, { layout: moved, paper: "letter" }).get("a")).toEqual(reports.get("a")!.rect);
  });

  test("a change that keeps every block's cells (an arrangement) keeps the printed rectangles; a paper change does not", () => {
    const arranged = { ...layout, pages: layout.pages.map((p) => ({ ...p, blocks: p.blocks.map((b) => (b.id === "a" ? { ...b, arrangement: "short" } : b)) })) };
    expect(printedRectsHold({ layout, paper: "letter" }, arranged.pages[0]!, "letter")).toBe(true);
    expect(printedRectsHold({ layout, paper: "letter" }, layout.pages[0]!, "a4")).toBe(false);
    expect(printedRectsHold(null, layout.pages[0]!, "letter")).toBe(false);
  });

  test("the pointer over a block as it printed points at that block, gutter included", () => {
    const r = reports.get("b")!.rect;
    expect(pointOn(r, { x: r.x + 1, y: r.y + 1 })).toBe(true);
    expect(pointOn(r, { x: r.x + r.w + 5, y: r.y + r.h + 5 })).toBe(true);
    expect(pointOn(r, { x: r.x, y: r.y - 1 })).toBe(false);
  });
});

describe("editing still changes the grid cells", () => {
  const rects = drawnRects(layout.pages[0], g, "letter", reports, { layout, paper: "letter" });

  test("dropping on the part of a printed block that lies in its neighbour's cells swaps with the printed block", () => {
    const dragged = blk("c", "vitals", 6, 10, 6, 6);
    const blocks = [...layout.pages[0]!.blocks, dragged];
    const start = { x: 42 + 6 * g.colPitch + 10, y: 40 + 12 * g.rowPitch };
    const drop = (now: { x: number; y: number }, drawn = rects) => dragIntent({ blocks, geometry: g, dragged, mode: "move", start, now, overPalette: false, rects: drawn });
    // Row 19 lies in the cells of "b" (rows 18-29) but in the printed rectangle of "a" (rows 10-20).
    const row19 = { x: 42 + 10, y: 40 + 19.5 * g.rowPitch };
    expect(drop(row19)).toMatchObject({ type: "swap", target: { id: "a" } });
    expect(drop(row19, new Map())).toMatchObject({ type: "swap", target: { id: "b" } });
    expect(drop({ x: 42 + 10, y: 40 + 22.5 * g.rowPitch })).toMatchObject({ type: "swap", target: { id: "b" } });
  });

  test("a resize of a flexed block counts from its cells, and the drop writes cells", () => {
    const start = { x: 100, y: 300 };
    const now = { x: 100, y: 300 + 2 * g.rowPitch };
    const i = dragIntent({ blocks: layout.pages[0]!.blocks, geometry: g, dragged: bottom, mode: "s", start, now, overPalette: false, rects });
    expect(i).toMatchObject({ type: "place", rect: { x: 0, y: 18, w: 6, h: 14 }, check: { ok: true } });
    const placed = setRect(layout, 0, "b", { x: 0, y: 18, w: 6, h: 14 });
    expect(placed.pages[0]!.blocks.find((b) => b.id === "b")).toMatchObject({ x: 0, y: 18, w: 6, h: 14 });
  });
});

describe("the web mock moves flexible edges as the engine does", () => {
  const info = { choice: "auto", design: { id: "general", name: "Borealis", label: "Borealis", accent: "#B38000", kind: "general" as const }, reason: "r", fellBack: false, artAmount: 45, artFollowsDefault: true, inkUse: { tier: "low" as const, percent: 2, pdfKb: 70 } };

  test("Compact: a flexible block reports its moved rectangle; its cells stay as designed", () => {
    const compact = builtinLayout("builtin:compact")!;
    const p = mockComposePreview(compact, "letter", info, []);
    const spells = compact.pages[0]!.blocks.find((b) => b.id === "p1-spells")!;
    const printed = p.blocks.find((r) => r.blockId === "p1-spells")!.rect;
    expect(printed).not.toEqual(cellRectPt(g, spells));
    expect(printed.x).toBe(cellRectPt(g, spells).x);
    expect(printed.w).toBe(cellRectPt(g, spells).w);
    expect(printed).toEqual(cellRectPt(g, flexBlocks(compact.pages[0]!.blocks).find((b) => b.id === "p1-spells")!));
    expect(builtinLayout("builtin:compact")!.pages[0]!.blocks.find((b) => b.id === "p1-spells")).toMatchObject({ y: 25, h: 23 });
  });

  test("an edge moves only between two flexible blocks on the same columns, never past a block's comfortable rows", () => {
    const flex = { options: { flex: true } };
    // In the catalogue Attacks "full" is comfortable at 5 rows and Features "summary" at 6: the 10-row features block
    // gives the 3-row attacks block 2 rows.
    const a = blk("a", "attacks", 0, 0, 6, 3, { arrangement: "full", ...flex });
    const b = blk("b", "features", 0, 3, 6, 10, { arrangement: "summary", ...flex });
    expect(flexBlocks([a, b]).map((x) => [x.y, x.h])).toEqual([[0, 5], [5, 8]]);
    expect(flexBlocks([a, { ...b, options: {} }]).map((x) => [x.y, x.h])).toEqual([[0, 3], [3, 10]]);
    expect(flexBlocks([a, { ...b, x: 1, w: 5 }]).map((x) => [x.y, x.h])).toEqual([[0, 3], [3, 10]]);
    // The other way: the lower block takes rows down to the upper one's comfortable height, and no further.
    expect(flexBlocks([{ ...a, h: 9 }, { ...b, y: 9, h: 2 }]).map((x) => [x.y, x.h])).toEqual([[0, 5], [5, 6]]);
    // The blocks handed in are not changed.
    expect(a).toMatchObject({ y: 0, h: 3 });
  });
});
