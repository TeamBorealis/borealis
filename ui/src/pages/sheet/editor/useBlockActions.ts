/**
 * Block edits wired to the history, the live region and the toasts (§11.2, §11.3, §15): place, add, swap, remove, inspector
 * changes and keyboard commands. Every change is one undo step; a swap or a removal offers Undo for 7 s.
 */
import { type KeyboardEvent, type RefObject, useCallback } from "react";
import type { BlockKindInfo, LayoutBlock, LayoutCatalogue, SwapDirection, SwapOutcome } from "../../../api/contract";
import { noNeighbourText, removedText, removedToast, spoken, swappedText, swappedToast } from "./announce";
import { addOutcome, keyOutcome, placeBlock, type Outcome } from "./blockActions";
import { firstFree, readingOrder, type CellRect } from "./geometry";
import { blockCommand } from "./keyboard";
import { covered, kindName, removeBlock, updateBlock } from "./layoutOps";
import { blockElement } from "./useBlockDrag";
import type { LayoutDoc } from "./useLayoutDoc";

export interface BlockActionDeps {
  doc: LayoutDoc;
  cat: LayoutCatalogue | null;
  page: number;
  /** Entries a block printed, from its report (for the removal toast). */
  placedOf(id: string): number | undefined;
  say(text: string): void;
  toast(text: string, opts?: { undo?: () => void; tone?: "info" | "error" }): void;
  inspectorRef: RefObject<HTMLHeadingElement>;
  pageRef: RefObject<HTMLDivElement>;
}

/** The arrow of a keyboard step as the engine names it. */
export function directionOf(dx: number, dy: number): SwapDirection {
  if (dx < 0) return "left";
  if (dx > 0) return "right";
  return dy < 0 ? "up" : "down";
}

/** Focus a block element by id after React has drawn it. */
export function focusBlock(pageEl: HTMLElement | null, id: string | null): void {
  requestAnimationFrame(() => {
    if (!pageEl) return;
    const el = blockElement(pageEl, id);
    (el ?? pageEl).focus?.();
  });
}

/** How many frames to wait for the inspector to be drawn before giving up. */
const INSPECTOR_FRAMES = 10;

/** Focus an element once React has drawn it (the inspector of a block just selected may take a few frames). */
export function focusWhenDrawn(ref: RefObject<HTMLElement>, frames = INSPECTOR_FRAMES): void {
  requestAnimationFrame(() => {
    if (ref.current) ref.current.focus();
    else if (frames > 0) focusWhenDrawn(ref, frames - 1);
  });
}

export function useBlockActions(d: BlockActionDeps) {
  const { doc, cat, page, say, toast } = d;
  const name = useCallback((kind: string) => kindName(cat, kind), [cat]);
  const blocks = doc.layout?.pages[page]?.blocks ?? [];

  const apply = useCallback((o: Outcome): boolean => {
    if (o.kind === "refused") { say(o.message); toast(o.message); return false; }
    if (o.kind !== "change") return false;
    doc.commit(o.layout, { selected: o.selected ?? null });
    say(o.message);
    return true;
  }, [doc, say, toast]);

  const undoLast = useCallback(() => { if (doc.undo()) say("Undone."); }, [doc, say]);

  const swap = useCallback(async (a: string, b: string, given: SwapOutcome | null) => {
    const layout = doc.layout;
    if (!layout) return;
    const o = given ?? await doc.swap(page, a, b);
    if (!o) return;
    doc.commit(o.layout, { selected: a });
    say(swappedText(o));
    toast(swappedToast(o), { undo: undoLast });
  }, [doc, page, say, toast, undoLast]);

  /** Alt+arrow (§11.2.7): the engine picks the neighbour, then the blocks swap as on a drop. */
  const swapToward = useCallback(async (id: string, direction: SwapDirection) => {
    const other = await doc.neighbour(page, id, direction);
    if (other) await swap(id, other, null);
    else { const m = noNeighbourText(); say(m); toast(m); }
  }, [doc, page, say, swap, toast]);

  const remove = useCallback((id: string) => {
    const layout = doc.layout;
    const b = layout?.pages[page]?.blocks.find((x) => x.id === id);
    if (!layout || !b) return;
    const order = readingOrder(layout.pages[page]!.blocks, layout.pages[page]!.order);
    const at = order.findIndex((x) => x.id === id);
    const next = order[at + 1] ?? order[at - 1] ?? null;
    const after = removeBlock(layout, page, id);
    doc.commit(after, { selected: null });
    say(removedText(name(b.kind)));
    toast(removedToast(name(b.kind), covered(after, b.kind), d.placedOf(id)), { undo: undoLast });
    focusBlock(d.pageRef.current, next?.id ?? null);
  }, [d, doc, name, page, say, toast, undoLast]);

  const place = useCallback((id: string, r: CellRect, action: "move" | "resize") => {
    if (doc.layout) apply(placeBlock(doc.layout, cat, page, id, r, action));
  }, [apply, cat, doc.layout, page]);

  const add = useCallback((kind: string, at?: CellRect) => {
    if (!doc.layout) return;
    const o = addOutcome(doc.layout, cat, page, kind, at);
    if (apply(o) && o.kind === "change" && o.selected) focusBlock(d.pageRef.current, o.selected);
  }, [apply, cat, d.pageRef, doc.layout, page]);

  /** Put an imported block that broke the grid rules back at the first free spot of its size (§10 unplaced tray). */
  const placeUnplaced = useCallback((index: number) => {
    const u = doc.unplaced[index];
    const layout = doc.layout;
    if (!u || !layout) return;
    const target = Math.min(u.page, layout.pages.length - 1);
    const spot = firstFree(layout.pages[target]?.blocks ?? [], Math.max(2, Math.min(12, u.block.w)), Math.max(2, Math.min(58, u.block.h)));
    if (!spot) { const m = `No free space for ${name(u.block.kind)} on page ${target + 1}.`; say(m); toast(m); return; }
    const pages = layout.pages.map((pg, i) => (i === target ? { ...pg, blocks: [...pg.blocks, { ...u.block, ...spot }] } : pg));
    doc.commit({ ...layout, pages }, { page: target, selected: u.block.id });
    doc.setUnplaced(doc.unplaced.filter((_, i) => i !== index));
    say(spoken(`${name(u.block.kind)} placed at column ${spot.x + 1}, row ${spot.y + 1}.`));
  }, [doc, name, say, toast]);

  const patch = useCallback((id: string, p: Partial<LayoutBlock>, message?: string) => {
    if (!doc.layout) return;
    doc.commit(updateBlock(doc.layout, page, id, p), { selected: id });
    if (message) say(spoken(message));
  }, [doc, page, say]);

  const onBlockKey = useCallback((e: KeyboardEvent<HTMLDivElement>, id: string) => {
    if (e.target !== e.currentTarget || !doc.layout) return;
    const cmd = blockCommand(e);
    if (!cmd) return;
    e.preventDefault();
    e.stopPropagation();
    if (cmd.type === "remove") remove(id);
    else if (cmd.type === "options") { doc.view({ selected: id }); focusWhenDrawn(d.inspectorRef); }
    else if (cmd.type === "cancel") doc.view({ selected: null });
    else if (cmd.type === "undo") undoLast();
    else if (cmd.type === "redo") { if (doc.redo()) say("Redone."); }
    else {
      const o = keyOutcome(doc.layout, cat, page, id, cmd);
      if (o.kind === "swap" && cmd.type === "swap") void swapToward(id, directionOf(cmd.dx, cmd.dy));
      else apply(o);
    }
  }, [apply, cat, d.inspectorRef, doc, page, remove, say, swapToward, undoLast]);

  return { name, blocks, apply, swap, remove, place, add, placeUnplaced, patch, onBlockKey, undoLast };
}

/** The header kind used for a new page (§11.1: a page starts with a slim header). */
export function headerKind(cat: LayoutCatalogue | null): BlockKindInfo | undefined {
  return cat?.kinds.find((k) => k.id === "header");
}
