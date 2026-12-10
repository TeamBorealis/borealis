import { describe, expect, test } from "vitest";
import { makeLayout } from "./__fixtures__/layout";
import { HISTORY_LIMIT, canRedo, canUndo, record, redo, setView, startHistory, undo } from "./history";
import { setRect } from "./layoutOps";

describe("undo history", () => {
  test("record, undo, redo; a new change clears redo", () => {
    const l0 = makeLayout();
    const l1 = setRect(l0, 0, "p1-vitals", { x: 6, y: 30, w: 6, h: 6 });
    const l2 = setRect(l1, 0, "p1-vitals", { x: 6, y: 40, w: 6, h: 6 });
    let h = startHistory({ layout: l0, page: 0, selected: null });
    expect(canUndo(h)).toBe(false);
    h = record(h, { layout: l1, page: 0, selected: "p1-vitals" });
    h = record(h, { layout: l2, page: 0, selected: "p1-vitals" });
    h = undo(h);
    expect(h.present.layout).toBe(l1);
    expect(canRedo(h)).toBe(true);
    h = redo(h);
    expect(h.present.layout).toBe(l2);
    h = undo(undo(h));
    expect(h.present.layout).toBe(l0);
    h = record(h, { layout: l2, page: 0, selected: null });
    expect(canRedo(h)).toBe(false);
  });

  test("selection and page changes are not undo steps; unchanged layouts record nothing", () => {
    const l0 = makeLayout();
    let h = startHistory({ layout: l0, page: 0, selected: null });
    h = setView(h, { selected: "p1-vitals" });
    expect(canUndo(h)).toBe(false);
    expect(h.present.selected).toBe("p1-vitals");
    expect(record(h, { ...h.present }).past).toHaveLength(0);
  });

  test("keeps at most the limit", () => {
    let h = startHistory({ layout: makeLayout(), page: 0, selected: null });
    for (let i = 0; i < HISTORY_LIMIT + 20; i++) h = record(h, { layout: { ...h.present.layout, name: `n${i}` }, page: 0, selected: null });
    expect(h.past.length).toBe(HISTORY_LIMIT);
  });
});
