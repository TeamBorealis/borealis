/**
 * What a move, resize or keyboard command does to a layout (spec §11.2, §15), as a pure decision the editor then applies:
 * a change with its announcement, a refusal with its reason, or a swap to ask the engine about.
 */
import type { LayoutCatalogue, LayoutBlock, SheetLayout } from "../../../api/contract";
import { addedText, cannotText, movedText, noNeighbourText, resizedText } from "./announce";
import { checkRect, firstFree, neighbour, rectOf, sameRect, type CellRect } from "./geometry";
import type { EditorCommand } from "./keyboard";
import { blockName, comfortableSize, kindName, kindOf, newBlock, setRect, addBlock } from "./layoutOps";

export type Outcome =
  | { kind: "change"; layout: SheetLayout; message: string; selected?: string }
  | { kind: "refused"; message: string }
  | { kind: "swap"; a: string; b: string }
  | { kind: "none" };

/** Move or resize `id` on `page` to `r` (pointer drop or keyboard). */
export function placeBlock(layout: SheetLayout, cat: LayoutCatalogue | null, page: number, id: string, r: CellRect, action: "move" | "resize"): Outcome {
  const blocks = layout.pages[page]?.blocks ?? [];
  const b = blocks.find((x) => x.id === id);
  if (!b) return { kind: "none" };
  if (sameRect(b, r)) return { kind: "none" };
  const check = checkRect(blocks, r, id);
  if (!check.ok) return { kind: "refused", message: cannotText(action, check.reason, check.other ? blockName(cat, check.other) : undefined) };
  const name = blockName(cat, b);
  return { kind: "change", layout: setRect(layout, page, id, r), message: action === "move" ? movedText(name, r) : resizedText(name, r), selected: id };
}

/** The result of a keyboard command on a focused block (undo / redo / remove / options are handled by the editor). */
export function keyOutcome(layout: SheetLayout, cat: LayoutCatalogue | null, page: number, id: string, cmd: EditorCommand): Outcome {
  const blocks = layout.pages[page]?.blocks ?? [];
  const b = blocks.find((x) => x.id === id);
  if (!b) return { kind: "none" };
  if (cmd.type === "move") return placeBlock(layout, cat, page, id, { ...rectOf(b), x: b.x + cmd.dx, y: b.y + cmd.dy }, "move");
  if (cmd.type === "resize") return placeBlock(layout, cat, page, id, { ...rectOf(b), w: b.w + cmd.dx, h: b.h + cmd.dy }, "resize");
  if (cmd.type === "swap") {
    const other = neighbour(blocks, b, cmd.dx, cmd.dy);
    return other ? { kind: "swap", a: id, b: other.id } : { kind: "refused", message: noNeighbourText() };
  }
  return { kind: "none" };
}

/** Add a block of `kind` at `at`, or at the first free spot of its comfortable size (§11.1). */
export function addOutcome(layout: SheetLayout, cat: LayoutCatalogue | null, page: number, kind: string, at?: CellRect): Outcome {
  const k = kindOf(cat, kind);
  if (!k) return { kind: "none" };
  const size = comfortableSize(cat, { id: "", kind, x: 0, y: 0, w: 2, h: 2 }) ?? { w: 2, h: 2 };
  const blocks = layout.pages[page]?.blocks ?? [];
  const spot = at ?? firstFree(blocks, size.w, size.h);
  if (!spot) return { kind: "refused", message: `No free space of ${size.w} by ${size.h} cells on page ${page + 1}. Add a page or make room.` };
  const check = checkRect(blocks, spot);
  if (!check.ok) return { kind: "refused", message: "Cannot place the block there." };
  const block: LayoutBlock = newBlock(layout, page, k, spot, kind);
  return { kind: "change", layout: addBlock(layout, page, block), message: addedText(kindName(cat, kind), spot), selected: block.id };
}
