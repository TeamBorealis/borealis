// MOCK of the sheet engine's editor seams (#87, spec §11.2, §13) for the web mock and vitest only. The app calls the real
// engine (`borealis_sheet::compose_preview`, `adapt_swap`, `better_arrangement`, `nearest_neighbour`); the browser cannot run Rust, so this
// file returns the engine's shapes from the grid and the catalogue's comfortable sizes alone. It measures no text:
// - a block is "overflowing" when its rectangle has less than half the area its arrangement is comfortable at
//   (flow blocks continue on a continuation page, whole blocks print in full there); everything else "fits";
// - a swap exchanges the two rectangles exactly and picks each block's arrangement by the last rules of §11.2.3 only
//   (the layout's family, the comfortable size that misses the rectangle by the fewest cells, the current one, catalogue
//   order); the arrangement menu's "fits better" is that pick for a block under its comfortable size;
// - flexible edges (`"flex": true`, spec §7 rule 12): where one flexible block sits right above another with the same
//   columns, the edge between them moves by whole rows so a block under its comfortable height takes the rows the other
//   has over its own (the engine measures text and also moves edges between groups of blocks); the report's `rect` is
//   the moved rectangle, as the engine's is;
// - page HTML is empty, so the canvas shows the block outlines only.
import type { SheetPaper } from "../types/settings";
import type {
  ArrangementInfo, BlockReport, ComposedPreview, DesignInfo, LayoutBlock, PreviewPage, SheetLayout, SwapBlock, SwapDirection,
  SwapOutcome,
} from "../types/sheetLayout";
import { apiError } from "./errors";
import { kindInfo } from "./sheet-catalogue";

/** A rectangle under this share of its arrangement's comfortable area does not hold its content in the mock. */
const CROWDED_SHARE = 0.5;
/** Structural floor of every block in rows (§6). */
const BLOCK_FLOOR = 2;

/** Letter / A4 grid (§5): left 42, top 40, right 570 / 553, bottom 736 / 794, 6 pt gutters. */
export function cellRect(paper: SheetPaper, b: Pick<LayoutBlock, "x" | "y" | "w" | "h">) {
  const [right, bottom] = paper === "a4" ? [553, 794] : [570, 736];
  const col = (right - 42 + 6) / 12;
  const row = (bottom - 40) / 58;
  return { x: 42 + b.x * col, y: 40 + b.y * row, w: b.w * col - 6, h: b.h * row - 6 };
}

const arrangementOf = (b: LayoutBlock): string => b.arrangement ?? kindInfo(b.kind)?.arrangements[0]?.id ?? "";
const arrangementInfo = (b: LayoutBlock, id = arrangementOf(b)): ArrangementInfo | undefined => kindInfo(b.kind)?.arrangements.find((a) => a.id === id);
const nameOf = (b: LayoutBlock): string => (typeof b.title === "string" && b.title.trim() ? b.title : kindInfo(b.kind)?.name ?? b.kind);

/** The rows a flexible block wants in the mock: its arrangement's comfortable height, at least the 2-row floor. */
const wantRows = (b: LayoutBlock): number => Math.max(BLOCK_FLOOR, arrangementInfo(b)?.h ?? b.h);
const isFlex = (b: LayoutBlock): boolean => b.options?.flex === true && !!kindInfo(b.kind);

/** A page's blocks with their flexible edges moved (top edge first); blocks without a flexible edge keep their cells. */
export function flexBlocks(blocks: readonly LayoutBlock[]): LayoutBlock[] {
  const out = blocks.map((b) => ({ ...b }));
  const edges = out
    .flatMap((a) => out.filter((b) => b.y === a.y + a.h && b.x === a.x && b.w === a.w).map((b) => [a, b] as const))
    .filter(([a, b]) => isFlex(a) && isFlex(b))
    .sort(([a], [b]) => a.y + a.h - (b.y + b.h));
  for (const [above, below] of edges) {
    const down = Math.min(wantRows(above) - above.h, below.h - wantRows(below));
    const up = Math.min(wantRows(below) - below.h, above.h - wantRows(above));
    const rows = down > 0 ? down : up > 0 ? -up : 0;
    above.h += rows;
    below.y += rows;
    below.h -= rows;
  }
  return out;
}

/** Entries that do not fit in the mock's estimate (0 = fits). */
function crowding(b: LayoutBlock, arrangement = arrangementOf(b)): number {
  const a = arrangementInfo(b, arrangement);
  if (!a) return 0;
  const want = a.w * a.h;
  return b.w * b.h < want * CROWDED_SHARE ? want - b.w * b.h : 0;
}

interface PagePlan { designed: number; continuation: number | null }

/** Printed page numbers: each designed page, then its continuation page when something on it overflows. */
function numberPages(layout: SheetLayout): PagePlan[] {
  let n = 0;
  return layout.pages.map((p) => {
    const designed = ++n;
    const continuation = flexBlocks(p.blocks).some((b) => crowding(b) > 0) ? ++n : null;
    return { designed, continuation };
  });
}

/** The mock compose preview of a layout in a look (`info` gives the design and its ink use). */
export function mockComposePreview(layout: SheetLayout, paper: SheetPaper, info: DesignInfo, notOnSheet: string[]): ComposedPreview {
  const plan = numberPages(layout);
  const pages: PreviewPage[] = plan.flatMap((p, i) => [
    { html: "", kind: { type: "designed" as const, index: i }, number: p.designed },
    ...(p.continuation === null ? [] : [{ html: "", kind: { type: "continuation" as const, index: i }, number: p.continuation }]),
  ]);
  const blocks: BlockReport[] = layout.pages.flatMap((pg, i) => flexBlocks(pg.blocks).map((b) => {
    const over = crowding(b);
    const whole = kindInfo(b.kind)?.fit === "whole";
    return {
      page: plan[i]!.designed, pageId: pg.id, blockId: b.id, name: nameOf(b), rect: cellRect(paper, b), arrangement: arrangementOf(b),
      fittedSize: b.fit?.base ?? layout.text.base, placed: 0, overflow: whole ? 0 : over,
      continuesOn: over > 0 && !whole ? plan[i]!.continuation : null, printedWholeOn: over > 0 && whole ? plan[i]!.continuation : null, warnings: [],
    };
  }));
  return {
    pages, blocks, notOnSheet, pageCount: pages.length, sheetPageCount: pages.length, cardPageCount: 0, inkUse: info.inkUse,
    design: { id: info.design.id, name: info.design.label, reason: info.reason, fellBack: info.fellBack },
  };
}

/** How far a comfortable size misses a rectangle, in cells (0 = it fits). */
const shortfall = (a: ArrangementInfo, w: number, h: number): number => Math.max(0, a.w - w) + Math.max(0, a.h - h);

/** The arrangement a block takes in its new rectangle (§11.2.3, comfortable sizes only). */
function adapt(b: LayoutBlock, classic: boolean): string {
  const all = kindInfo(b.kind)?.arrangements ?? [];
  const family = all.filter((a) => a.classic === classic);
  const pool = family.length ? family : all;
  const current = arrangementOf(b);
  const ranked = pool
    .map((a, i) => ({ a, i, miss: shortfall(a, b.w, b.h), over: crowding(b, a.id) }))
    .sort((p, q) => p.over - q.over || p.miss - q.miss || Number(q.a.id === current) - Number(p.a.id === current) || p.i - q.i);
  return ranked[0]?.a.id ?? current;
}

function describe(b: LayoutBlock, before: string, base: number): SwapBlock {
  const arrangement = arrangementOf(b);
  const a = arrangementInfo(b);
  const changed = arrangement !== before;
  const over = crowding(b);
  const whole = kindInfo(b.kind)?.fit === "whole";
  const state = over === 0 ? "fits" : whole ? "printed in full on an extra page" : `+${over} continue on an extra page`;
  const detail = changed ? `→ ${(a?.name ?? arrangement).toLowerCase()}, ${state}` : state;
  return {
    blockId: b.id, name: nameOf(b), cells: [b.x, b.y, b.w, b.h], arrangement, arrangementName: a?.name ?? arrangement, arrangementChanged: changed,
    fittedSize: b.fit?.base ?? base, overflow: whole ? 0 : over, continuesOn: null, printedWholeOn: null, detail, badge: `${nameOf(b)}: ${detail}`,
  };
}

/** Drop block `a` on block `b` of page `page`: the rectangles are exchanged exactly and each block adapts. */
export function mockAdaptSwap(layout: SheetLayout, page: number, a: string, b: string): SwapOutcome {
  const pg = layout.pages[page];
  const ba = pg?.blocks.find((x) => x.id === a);
  const bb = pg?.blocks.find((x) => x.id === b);
  if (!pg || !ba || !bb || a === b) throw apiError("invalid_argument", "Cannot swap: choose two different blocks of the same page.");
  const classic = layout.style === "classic";
  const moved = (x: LayoutBlock, to: LayoutBlock): LayoutBlock => {
    const next = { ...x, x: to.x, y: to.y, w: to.w, h: to.h };
    const best = adapt(next, classic);
    return best === arrangementOf(x) ? next : { ...next, arrangement: best };
  };
  const na = moved(ba, bb);
  const nb = moved(bb, ba);
  const next: SheetLayout = { ...layout, pages: layout.pages.map((p, i) => (i !== page ? p : { ...p, blocks: p.blocks.map((x) => (x.id === a ? na : x.id === b ? nb : x)) })) };
  const sa = describe(na, arrangementOf(ba), layout.text.base);
  const sb = describe(nb, arrangementOf(bb), layout.text.base);
  return { layout: next, blocks: [sa, sb], toast: `Swapped ${sa.name} (${sa.detail}) and ${sb.name} (${sb.detail}).` };
}

/** The arrangement a block below its comfortable size fits better in (§11.2.8): the swap's pick, when it is another. */
export function mockBetterArrangement(layout: SheetLayout, page: number, block: string): string | null {
  const b = layout.pages[page]?.blocks.find((x) => x.id === block);
  if (!b) throw apiError("invalid_argument", "Cannot measure the block: the page has no such block.");
  const a = arrangementInfo(b);
  if (!a || shortfall(a, b.w, b.h) === 0) return null;
  const best = adapt(b, layout.style === "classic");
  return best === arrangementOf(b) ? null : best;
}

/** The engine's Alt+arrow neighbour (§11.2.7): nearest gap, then largest overlap, then reading order (top, start). */
export function mockNearestNeighbour(layout: SheetLayout, page: number, block: string, direction: SwapDirection): string | null {
  const blocks = layout.pages[page]?.blocks ?? [];
  const me = blocks.find((x) => x.id === block);
  if (!me) return null;
  const overlap = (a0: number, a1: number, b0: number, b1: number) => Math.min(a1, b1) - Math.max(a0, b0);
  const measure = (c: LayoutBlock): [number, number] => {
    if (direction === "right") return [c.x - (me.x + me.w), overlap(me.y, me.y + me.h, c.y, c.y + c.h)];
    if (direction === "left") return [me.x - (c.x + c.w), overlap(me.y, me.y + me.h, c.y, c.y + c.h)];
    if (direction === "down") return [c.y - (me.y + me.h), overlap(me.x, me.x + me.w, c.x, c.x + c.w)];
    return [me.y - (c.y + c.h), overlap(me.x, me.x + me.w, c.x, c.x + c.w)];
  };
  const best = blocks
    .filter((c) => c.id !== me.id)
    .map((c) => ({ c, m: measure(c) }))
    .filter(({ m: [gap, shared] }) => gap >= 0 && shared > 0)
    .sort((p, q) => p.m[0] - q.m[0] || q.m[1] - p.m[1] || p.c.y - q.c.y || p.c.x - q.c.x)[0];
  return best?.c.id ?? null;
}
