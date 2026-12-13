import { describe, expect, test } from "vitest";
import type { BlockReport } from "../../../api/contract";
import { CAT, blk, makeLayout } from "./__fixtures__/layout";
import { betterArrangement, clamp, fitLine, fitValues, kindOptions, optionValue, readout, smallTextWarning } from "./inspectorState";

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

  test("readout gives 1-based position, size and comfortable size", () => {
    expect(readout(blk("b", "skills", 6, 5, 2, 8), CAT)).toBe("Column 7, row 6 · 2 × 8 cells · comfortable 3 × 18 (smaller: text shrinks, then continues)");
    expect(readout(blk("b", "skills", 0, 0, 3, 18), CAT)).toBe("Column 1, row 1 · 3 × 18 cells · comfortable 3 × 18");
  });

  test("fit line: nothing before the first preview; fits, shrunk, continues, printed whole", () => {
    const fit = { shrink: true, base: 7.5, min: 6 };
    expect(fitLine(undefined, fit)).toBeNull();
    expect(fitLine(report(), fit)).toEqual({ text: "Fits at 7.5 pt.", tone: "ok" });
    expect(fitLine(report({ fittedSize: 6.4 }), fit)).toEqual({ text: "Fits. Text shrunk to 6.4 pt.", tone: "ok" });
    expect(fitLine(report({ overflow: 3, continuesOn: 4, fittedSize: 6 }), fit)?.text).toBe("3 entries continue on page 4. Text is at 6.0 pt. Make the block bigger or lower the smallest size.");
    expect(fitLine(report({ printedWholeOn: 5 }), fit)?.tone).toBe("bad");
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
