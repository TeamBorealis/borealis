import { describe, expect, test } from "vitest";
import { blk } from "./__fixtures__/layout";
import { dragIntent, newBlockSpot } from "./dragPlan";
import { paperGeometry } from "./geometry";

const g = paperGeometry("letter");
/** The page point at the centre of a cell. */
const pt = (cx: number, cy: number) => ({ x: g.left + (cx + 0.5) * g.colPitch, y: g.top + (cy + 0.5) * g.rowPitch });

describe("drag intent (§11.2, §11.3)", () => {
  const a = blk("a", "skills", 0, 0, 4, 6);
  const vitals = blk("v", "vitals", 6, 0, 6, 6);
  const blocks = [a, vitals];
  const base = { blocks, geometry: g, dragged: a, mode: "move" as const, overPalette: false };

  test("no movement is idle", () => {
    expect(dragIntent({ ...base, start: pt(1, 1), now: pt(1, 1) })).toEqual({ type: "idle" });
  });

  test("the pointer over another block swaps, whatever the ghost overlaps", () => {
    expect(dragIntent({ ...base, start: pt(1, 1), now: pt(7, 1) })).toMatchObject({ type: "swap", target: { id: "v" } });
  });

  test("the pointer on empty cells with the ghost partly over a block is refused with the block named", () => {
    const i = dragIntent({ ...base, start: pt(0, 0), now: pt(3, 0) });
    expect(i).toMatchObject({ type: "place", rect: { x: 3, y: 0 }, check: { ok: false, reason: "overlap", other: { id: "v" } } });
  });

  test("free cells move; the palette deletes", () => {
    expect(dragIntent({ ...base, start: pt(0, 0), now: pt(0, 10) })).toMatchObject({ type: "place", rect: { x: 0, y: 10 }, check: { ok: true } });
    expect(dragIntent({ ...base, start: pt(0, 0), now: pt(0, 10), overPalette: true })).toEqual({ type: "delete" });
  });

  test("resizing never swaps and is limited by other blocks", () => {
    const i = dragIntent({ ...base, mode: "e", start: pt(3, 3), now: pt(8, 3) });
    expect(i).toMatchObject({ type: "place", check: { ok: false, reason: "overlap" } });
    const ok = dragIntent({ ...base, mode: "s", start: pt(3, 5), now: pt(3, 9) });
    expect(ok).toMatchObject({ type: "place", rect: { x: 0, y: 0, w: 4, h: 10 }, check: { ok: true } });
  });

  test("a new block lands with the pointer cell as its corner", () => {
    expect(newBlockSpot(blocks, g, pt(0, 20), { w: 6, h: 6 })).toEqual({ rect: { x: 0, y: 20, w: 6, h: 6 }, check: { ok: true } });
  });
});
