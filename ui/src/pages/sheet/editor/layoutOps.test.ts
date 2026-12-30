import { describe, expect, test } from "vitest";
import { CAT, blk, makeLayout } from "./__fixtures__/layout";
import {
  addBlock, addPage, arrangementName, comfortableSize, covered, duplicatePage, frameOf, kindName, moveInOrder, movePage, newBlock,
  newBlockId, notOnSheet, placedKinds, removeBlock, removePage, setRect, titleOf, updateBlock, blockName,
} from "./layoutOps";

describe("lookups", () => {
  test("names, arrangements, comfortable size, title and frame defaults", () => {
    expect(kindName(CAT, "vitals")).toBe("Vitals");
    expect(kindName(CAT, "future-thing")).toBe("Unknown block (needs a newer Borealis)");
    expect(arrangementName(CAT, "skills", "cols3")).toBe("3 columns");
    expect(comfortableSize(CAT, blk("a", "skills", 0, 0, 2, 2, { arrangement: "cols3" }))).toEqual({ w: 9, h: 6 });
    expect(comfortableSize(CAT, blk("a", "nope", 0, 0, 2, 2))).toBeNull();
    expect(titleOf(CAT, blk("a", "vitals", 0, 0, 2, 2))).toBe("Vitals");
    expect(titleOf(CAT, blk("a", "vitals", 0, 0, 2, 2, { title: "HP" }))).toBe("HP");
    expect(titleOf(CAT, blk("a", "vitals", 0, 0, 2, 2, { title: null }))).toBeNull();
    expect(frameOf(CAT, blk("a", "features", 0, 0, 2, 2))).toBe("card");
    expect(frameOf(CAT, blk("a", "features", 0, 0, 2, 2, { frame: "line" }))).toBe("line");
  });
});

describe("immutable block edits", () => {
  test("update, move and remove return new layouts and leave the input alone", () => {
    const l = makeLayout();
    const frozen = JSON.stringify(l);
    const moved = setRect(l, 0, "p1-vitals", { x: 6, y: 20, w: 6, h: 6 });
    expect(moved.pages[0]!.blocks.find((b) => b.id === "p1-vitals")).toMatchObject({ x: 6, y: 20 });
    const renamed = updateBlock(l, 0, "p1-vitals", { title: "Hit points" });
    expect(renamed.pages[0]!.blocks.find((b) => b.id === "p1-vitals")!.title).toBe("Hit points");
    const withOrder = { ...l, pages: [{ ...l.pages[0]!, order: ["p1-vitals", "p1-header"] }] };
    const removed = removeBlock(withOrder, 0, "p1-vitals");
    expect(removed.pages[0]!.blocks.map((b) => b.id)).not.toContain("p1-vitals");
    expect(removed.pages[0]!.order).toEqual(["p1-header"]);
    expect(JSON.stringify(l)).toBe(frozen);
  });

  test("new blocks get page-scoped ids and the default arrangement", () => {
    const l = makeLayout();
    expect(newBlockId(l, 0, "features")).toBe("p1-features");
    expect(newBlockId(l, 0, "vitals")).toBe("p1-vitals-2");
    const b = newBlock(l, 0, CAT.kinds.find((k) => k.id === "skills")!, { x: 0, y: 40, w: 3, h: 6 });
    expect(b).toMatchObject({ id: "p1-skills", kind: "skills", arrangement: "list", x: 0, y: 40 });
    expect(addBlock(l, 0, b).pages[0]!.blocks).toHaveLength(5);
  });
});

describe("pages", () => {
  test("add starts with a slim header; duplicate renames ids; remove keeps one page; move reorders", () => {
    const l = makeLayout();
    const two = addPage(l, CAT.kinds[0]);
    expect(two.pages[1]).toMatchObject({ id: "p2", role: "other", print: "always" });
    expect(two.pages[1]!.blocks[0]).toMatchObject({ id: "p2-header", kind: "header", arrangement: "slim", w: 12, h: 3 });
    const dup = duplicatePage(l, 0);
    expect(dup.pages).toHaveLength(2);
    expect(dup.pages[1]!.blocks.map((b) => b.id)).toEqual(["p2-header", "p2-abilities", "p2-vitals", "p2-attacks"]);
    expect(removePage(l, 0)).toBe(l);
    expect(removePage(dup, 0).pages.map((p) => p.id)).toEqual(["p2"]);
    expect(movePage(dup, 1, -1).pages.map((p) => p.id)).toEqual(["p2", "p1"]);
    expect(movePage(dup, 1, 1)).toBe(dup);
  });

  test("reading order moves one block at a time", () => {
    const l = makeLayout();
    const ids = ["p1-header", "p1-abilities", "p1-vitals"];
    expect(moveInOrder(l, 0, ids, "p1-vitals", -1).pages[0]!.order).toEqual(["p1-header", "p1-vitals", "p1-abilities"]);
    expect(moveInOrder(l, 0, ids, "p1-header", -1)).toBe(l);
  });
});

describe("coverage (§11.3)", () => {
  test("skills count as shown by abilities with nested skills; missing core kinds are listed", () => {
    const l = makeLayout();
    expect(placedKinds(l).has("vitals")).toBe(true);
    expect(covered(l, "skills")).toBe(false);
    expect(notOnSheet(l, CAT).map((k) => k.id)).toEqual(["skills"]);
    const nested = updateBlock(l, 0, "p1-abilities", { arrangement: "nested" });
    expect(covered(nested, "skills")).toBe(true);
    expect(notOnSheet(nested, CAT)).toEqual([]);
  });

  test("features count as shown when their blocks together show every group (#142)", () => {
    const part = (g: string, y: number) => blk(g, "features", 0, y, 4, 4, { options: { groups: g } });
    const some = ["class", "species", "feats"].reduce((l, g, i) => addBlock(l, 0, part(g, 30 + i * 4)), makeLayout([]));
    expect(covered(some, "features")).toBe(false);
    expect(covered(addBlock(some, 0, part("other", 50)), "features")).toBe(true);
    expect(covered(addBlock(some, 0, part("all", 50)), "features")).toBe(true);
    expect(covered(addBlock(some, 0, blk("f", "features", 0, 50, 4, 4)), "features")).toBe(true);
  });

  test("a features block for one group goes by the group's name (#142)", () => {
    const part = blk("f", "features", 0, 30, 4, 4, { options: { groups: "class" } });
    expect(blockName(CAT, part)).toBe("Class features");
    expect(titleOf(CAT, part)).toBe("Class features");
    expect(titleOf(CAT, { ...part, title: "Tricks" })).toBe("Tricks");
    expect(blockName(CAT, { ...part, options: { groups: "all" } })).toBe("Features & traits");
    expect(blockName(CAT, blk("v", "vitals", 0, 0, 4, 4))).toBe("Vitals");
  });

  test("slots count as shown by a spell table, not by a spell list by level", () => {
    const l = makeLayout();
    expect(covered(l, "slots")).toBe(false);
    const table = addBlock(l, 0, blk("s", "spells", 0, 40, 12, 10));
    expect(covered(table, "slots")).toBe(true);
    expect(covered(updateBlock(table, 0, "s", { arrangement: "by-level" }), "slots")).toBe(false);
  });
});
