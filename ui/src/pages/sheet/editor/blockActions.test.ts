import { describe, expect, test } from "vitest";
import { CAT, blk, makeLayout } from "./__fixtures__/layout";
import { addOutcome, keyOutcome, placeBlock } from "./blockActions";

describe("keyboard and pointer outcomes", () => {
  const l = makeLayout();

  test("arrow moves one cell and announces the new place", () => {
    const o = keyOutcome(l, CAT, 0, "p1-vitals", { type: "move", dx: 0, dy: 1 });
    expect(o).toMatchObject({ kind: "change", message: "Vitals moved to column 7, row 7. 6 by 6 cells.", selected: "p1-vitals" });
  });

  test("a move into another block is refused with its name and the Alt+arrow hint", () => {
    const o = keyOutcome(l, CAT, 0, "p1-vitals", { type: "move", dx: 0, dy: -1 });
    expect(o).toEqual({ kind: "refused", message: "Cannot move: overlaps Header. Alt+arrow swaps them." });
  });

  test("Shift+arrow resizes from the end and bottom edges, never below 2 x 2", () => {
    expect(keyOutcome(l, CAT, 0, "p1-vitals", { type: "resize", dx: 0, dy: 1 })).toMatchObject({ kind: "change" });
    const small = makeLayout([blk("s", "notes", 0, 40, 2, 2)]);
    expect(keyOutcome(small, CAT, 0, "s", { type: "resize", dx: -1, dy: 0 })).toEqual({ kind: "refused", message: "Cannot resize: a block is at least 2 by 2 cells." });
  });

  test("Alt+arrow asks to swap with the nearest neighbour, or says there is none", () => {
    expect(keyOutcome(l, CAT, 0, "p1-vitals", { type: "swap", dx: 0, dy: -1 })).toEqual({ kind: "swap", a: "p1-vitals", b: "p1-header" });
    expect(keyOutcome(l, CAT, 0, "p1-header", { type: "swap", dx: 0, dy: -1 })).toEqual({ kind: "refused", message: "No block in that direction." });
  });

  test("placing on the same rect does nothing", () => {
    expect(placeBlock(l, CAT, 0, "p1-vitals", { x: 6, y: 5, w: 6, h: 6 }, "move")).toEqual({ kind: "none" });
  });

  test("adding uses the comfortable size at the first free spot, or refuses when full", () => {
    // A features block for one group is an ordinary features block with the option (#142).
    const feats = addOutcome(makeLayout([]), CAT, 0, "features:feats");
    expect(feats).toMatchObject({ kind: "change", message: "Feats added at column 1, row 1. 6 by 12 cells.", layout: { pages: [{ blocks: [{ kind: "features", options: { groups: "feats" } }] }] } });
    const o = addOutcome(l, CAT, 0, "vitals");
    expect(o).toMatchObject({ kind: "change", selected: "p1-vitals-2" });
    if (o.kind === "change") expect(o.layout.pages[0]!.blocks.at(-1)).toMatchObject({ x: 3, y: 22, w: 6, h: 6 });
    const full = makeLayout([blk("f", "notes", 0, 0, 12, 58)]);
    expect(addOutcome(full, CAT, 0, "vitals")).toEqual({ kind: "refused", message: "No free space of 6 by 6 cells on page 1. Add a page or make room." });
  });
});
