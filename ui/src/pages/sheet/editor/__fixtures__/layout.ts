/** Small catalogue and layout for the editor's unit tests. */
import type { BlockKindInfo, LayoutBlock, LayoutCatalogue, SheetLayout, SwapBlock, SwapOutcome } from "../../../../api/contract";

const kind = (id: string, name: string, extra: Partial<BlockKindInfo> = {}): BlockKindInfo => ({
  id, name, group: "core", fit: "flow", repeat: false, core: false, frame: "open", title: name,
  arrangements: [{ id: "list", name: "List", w: 4, h: 6, classic: false }], ...extra,
});

export const CAT: LayoutCatalogue = {
  kinds: [
    kind("header", "Header", { core: true, title: null, arrangements: [{ id: "full", name: "Full", w: 12, h: 5, classic: false }, { id: "slim", name: "Slim", w: 12, h: 3, classic: false }] }),
    kind("abilities", "Abilities", { core: true, arrangements: [{ id: "column", name: "Column", w: 3, h: 30, classic: false }, { id: "nested", name: "Nested skills", w: 4, h: 30, classic: false }, { id: "grid", name: "Grid", w: 6, h: 8, classic: false }] }),
    kind("skills", "Skills", { core: true, arrangements: [{ id: "list", name: "List", w: 3, h: 18, classic: false }, { id: "cols3", name: "3 columns", w: 9, h: 6, classic: false }] }),
    kind("vitals", "Vitals", { core: true, group: "combat", arrangements: [{ id: "cards", name: "Cards", w: 6, h: 6, classic: false }] }),
    kind("attacks", "Weapons & damage cantrips", { core: true, group: "combat", repeat: false, arrangements: [{ id: "table", name: "Name, hit, damage, notes", w: 6, h: 8, classic: false }, { id: "short", name: "Name, hit, damage", w: 4, h: 6, classic: false }] }),
    kind("features", "Features & traits", { group: "combat", repeat: true, frame: "card", arrangements: [{ id: "flow", name: "Flowing text", w: 6, h: 12, classic: false }] }),
    kind("notes", "Notes", { group: "story", fit: "fill" }),
  ],
  grid: { columns: 12, rows: 58, floor: 2, textFloor: 5.5, textWarn: 6, baseRange: [6, 10], minRange: [5.5, 8] },
};

export const blk = (id: string, k: string, x: number, y: number, w: number, h: number, extra: Partial<LayoutBlock> = {}): LayoutBlock => ({ id, kind: k, x, y, w, h, ...extra });

export function makeLayout(blocks: LayoutBlock[] = [
  blk("p1-header", "header", 0, 0, 12, 5),
  blk("p1-abilities", "abilities", 0, 5, 3, 30),
  blk("p1-vitals", "vitals", 6, 5, 6, 6),
  blk("p1-attacks", "attacks", 3, 14, 6, 8),
]): SheetLayout {
  return {
    format: "borealis.sheet-layout", version: 1, id: "test-layout", name: "Test", edition: "any",
    grid: { columns: 12, rows: 58 }, text: { base: 7.5, min: 6 }, continuation: { columns: 2 },
    pages: [{ id: "p1", role: "core", print: "always", blocks }],
  };
}

export const side = (blockId: string, extra: Partial<SwapBlock> = {}): SwapBlock => {
  const b: SwapBlock = {
    blockId, name: blockId, cells: [0, 0, 2, 2], arrangement: "list", arrangementName: "List", arrangementChanged: false, fittedSize: 7.5,
    overflow: 0, continuesOn: null, printedWholeOn: null, detail: "fits", badge: "", ...extra,
  };
  return { ...b, badge: extra.badge ?? `${b.name}: ${b.detail}` };
};

export function swapOutcome(layout: SheetLayout, a: string, b: string, sa: Partial<SwapBlock> = {}, sb: Partial<SwapBlock> = {}): SwapOutcome {
  const blocks: [SwapBlock, SwapBlock] = [side(a, sa), side(b, sb)];
  return { layout, blocks, toast: `Swapped ${blocks[0].name} (${blocks[0].detail}) and ${blocks[1].name} (${blocks[1].detail}).` };
}
