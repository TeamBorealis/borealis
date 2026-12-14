import { describe, expect, test } from "vitest";
import type { BlockReport, ComposedPreview, PreviewPage, SheetLayout } from "../../../api/contract";
import { blk, makeLayout } from "./__fixtures__/layout";
import { continuationsOf, continuedFrom, designedIndexOf, designedPage, reportsOf } from "./previewPages";
import { directionOf } from "./useBlockActions";

const report = (pageId: string, blockId: string, page: number): BlockReport => ({
  page, pageId, blockId, name: blockId, rect: { x: 0, y: 0, w: 1, h: 1 }, arrangement: "list", fittedSize: 7.5, placed: 1, overflow: 0,
  continuesOn: null, printedWholeOn: null, warnings: [],
});

const pg = (kind: PreviewPage["kind"], number: number): PreviewPage => ({ html: `<p>${number}</p>`, kind, number });

/** Three layout pages; the middle one ("p2", has-content) did not print, page 1 has a continuation page. */
function threePages(): { layout: SheetLayout; preview: ComposedPreview } {
  const base = makeLayout();
  const layout: SheetLayout = {
    ...base,
    pages: [
      base.pages[0]!,
      { id: "p2", role: "spells", print: "has-content", blocks: [blk("p2-spells", "notes", 0, 0, 12, 20)] },
      { id: "p3", role: "story", print: "always", blocks: [blk("p3-notes", "notes", 0, 0, 12, 20)] },
    ],
  };
  const preview: ComposedPreview = {
    pages: [pg({ type: "designed", index: 0 }, 1), pg({ type: "continuation", index: 0 }, 2), pg({ type: "designed", index: 1 }, 3)],
    blocks: [report("p1", "p1-vitals", 1), report("p1", "p1-attacks", 1), report("p3", "p3-notes", 3)],
    notOnSheet: [], pageCount: 3, sheetPageCount: 3, cardPageCount: 0, design: { id: "general", name: "Borealis", reason: "", fellBack: false },
    inkUse: { tier: "low", percent: 2, pdfKb: 60 },
  };
  return { layout, preview };
}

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
