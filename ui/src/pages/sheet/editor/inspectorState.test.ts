import { describe, expect, test } from "vitest";
import type { BlockReport } from "../../../api/contract";
import { CAT, blk, makeLayout } from "./__fixtures__/layout";
import { betterArrangement, clamp, fitStatus, fitValues, kindOptions, optionValue, smallTextWarning } from "./inspectorState";

const report = (extra: Partial<BlockReport> = {}): BlockReport => ({
  page: 1, pageId: "p1", blockId: "b", name: "Skills", rect: { x: 0, y: 0, w: 10, h: 10 }, arrangement: "list", fittedSize: 7.5, placed: 10, overflow: 0,
  continuesOn: null, printedWholeOn: null, warnings: [], ...extra,
});

describe("inspector values", () => {
  const l = makeLayout();
  test("text sizes come from the block, else the layout, clamped to the catalogue ranges", () => {
    expect(fitValues(l, blk("b", "skills", 0, 0, 3, 18), CAT)).toEqual({ shrink: true, base: 7.5, min: 6 });
    expect(fitValues(l, blk("b", "skills", 0, 0, 3, 18, { fit: { base: 14, min: 2, shrink: false } }), CAT)).toEqual({ shrink: false, base: 10, min: 5.5 });
    expect(clamp(6.04, [5.5, 8])).toBe(6);
  });

  test("< 6 pt warning", () => {
    expect(smallTextWarning(5.5, CAT)).toBe("Below 6 pt may be hard to read in print.");
    expect(smallTextWarning(6, CAT)).toBeNull();
  });

  test("fit status: nothing before the first preview; fits, shrunk, continues, printed whole", () => {
    const fit = { shrink: true, base: 7.5, min: 6 };
    expect(fitStatus(undefined, fit)).toBeNull();
    expect(fitStatus(report(), fit)).toEqual({ text: "Fits at 7.5 pt", tone: "ok" });
    expect(fitStatus(report({ fittedSize: 6.4 }), fit)).toEqual({ text: "Fits, shrunk to 6.4 pt", tone: "ok" });
    expect(fitStatus(report({ overflow: 3, continuesOn: 4, fittedSize: 6 }), fit)).toEqual({ text: "3 continue on page 4 at 6.0 pt", tone: "warn" });
    expect(fitStatus(report({ page: 1, overflow: 3, continuesOn: 1, fittedSize: 5.8 }), fit)).toEqual({ text: "Goes on in the next block at 5.8 pt", tone: "ok" });
    expect(fitStatus(report({ printedWholeOn: 5 }), fit)).toEqual({ text: "Too small: prints in full on page 5", tone: "bad" });
  });

  test("a better arrangement is offered only when the block is below comfortable size", () => {
    expect(betterArrangement(l, blk("b", "skills", 0, 0, 9, 6), CAT)?.id).toBe("cols3");
    expect(betterArrangement(l, blk("b", "skills", 0, 0, 3, 18), CAT)).toBeNull();
    expect(betterArrangement(l, blk("b", "skills", 0, 0, 2, 2), CAT)).toBeNull();
  });

  test("kind options default to following the sheet settings", () => {
    const o = kindOptions("abilities")[0]!;
    expect(optionValue(blk("b", "abilities", 0, 0, 3, 30), o)).toBe("setting");
    expect(optionValue(blk("b", "abilities", 0, 0, 3, 30, { options: { bigNumber: "score" } }), o)).toBe("score");
    expect(kindOptions("vitals")).toEqual([]);
  });
});
