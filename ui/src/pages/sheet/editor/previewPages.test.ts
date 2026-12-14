import { describe, expect, test } from "vitest";
import type { ComposedPreview, SheetLayout } from "../../../api/contract";
import { makeLayout, pg, threePages } from "./__fixtures__/layout";
import { continuationsOf, continuedFrom, designedIndexOf, designedPage, reportsOf } from "./previewPages";
import { directionOf } from "./useBlockActions";

describe("editor pages in the engine's preview", () => {
  test("a layout page finds its preview page through its blocks' reports, skipping pages that did not print", () => {
    const { layout, preview } = threePages();
    expect(designedIndexOf(preview, layout, 0)).toBe(0);
    expect(designedIndexOf(preview, layout, 1)).toBeNull();
    expect(designedIndexOf(preview, layout, 2)).toBe(1);
    expect(designedPage(preview, layout, 2)?.number).toBe(3);
    expect(designedPage(preview, layout, 1)).toBeNull();
    expect(designedPage(null, layout, 0)).toBeNull();
  });

  test("continuation pages follow their designed page and know its printed number", () => {
    const { layout, preview } = threePages();
    const conts = continuationsOf(preview, layout, 0);
    expect(conts.map((c) => c.number)).toEqual([2]);
    expect(continuedFrom(preview, conts[0]!)).toBe(1);
    expect(continuationsOf(preview, layout, 2)).toEqual([]);
  });

  test("reports are matched by page id", () => {
    const { layout, preview } = threePages();
    expect([...reportsOf(preview, layout, 0).keys()]).toEqual(["p1-vitals", "p1-attacks"]);
    expect([...reportsOf(preview, layout, 2).keys()]).toEqual(["p3-notes"]);
    expect(reportsOf(preview, layout, 1).size).toBe(0);
  });

  test("a page without blocks matches by position when every page printed", () => {
    const layout: SheetLayout = { ...makeLayout(), pages: [{ id: "e", role: "other", print: "always", blocks: [] }] };
    const preview: ComposedPreview = { ...threePages().preview, pages: [pg({ type: "designed", index: 0 }, 1)], blocks: [] };
    expect(designedPage(preview, layout, 0)?.number).toBe(1);
  });

  test("keyboard steps name the engine's directions", () => {
    expect([directionOf(-1, 0), directionOf(1, 0), directionOf(0, -1), directionOf(0, 1)]).toEqual(["left", "right", "up", "down"]);
  });
});
