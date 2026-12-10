/** Page edits from the strip and the page inspector (§11.1): each one undoable, announced. */
import { useCallback } from "react";
import type { LayoutCatalogue, PageRole, PrintRule, SheetLayout } from "../../../api/contract";
import { useConfirm } from "../../../components";
import { readingOrder } from "./geometry";
import { addPage, duplicatePage, moveInOrder, movePage, removePage, updatePage } from "./layoutOps";
import { headerKind } from "./useBlockActions";
import type { LayoutDoc } from "./useLayoutDoc";

export function usePageActions({ doc, cat, page, say, onPage }: {
  doc: LayoutDoc; cat: LayoutCatalogue | null; page: number; say(text: string): void; onPage(): void;
}) {
  const confirm = useConfirm();
  const layout = doc.layout;

  const add = useCallback(() => {
    if (!layout) return;
    const next = addPage(layout, headerKind(cat));
    doc.commit(next, { page: next.pages.length - 1, selected: null });
    onPage();
    say(`Page ${next.pages.length} added.`);
  }, [cat, doc, layout, onPage, say]);

  const duplicate = useCallback(() => {
    if (!layout) return;
    doc.commit(duplicatePage(layout, page), { page: page + 1, selected: null });
    onPage();
    say(`Page ${page + 1} duplicated as page ${page + 2}.`);
  }, [doc, layout, onPage, page, say]);

  const move = useCallback((delta: number) => {
    if (!layout) return;
    const to = page + delta;
    if (to < 0 || to >= layout.pages.length) return;
    doc.commit(movePage(layout, page, delta), { page: to, selected: null });
    onPage();
    say(`Page moved to position ${to + 1}.`);
  }, [doc, layout, onPage, page, say]);

  const remove = useCallback(async () => {
    if (!layout || layout.pages.length < 2) return;
    const n = layout.pages[page]?.blocks.length ?? 0;
    if (n > 0) {
      const r = await confirm({ title: `Remove page ${page + 1}?`, body: `It has ${n} ${n === 1 ? "block" : "blocks"}. You can undo this.`, confirmLabel: "Remove page", danger: true });
      if (r !== "confirm") return;
    }
    doc.commit(removePage(layout, page), { page: Math.max(0, page - 1), selected: null });
    onPage();
    say(`Page ${page + 1} removed. Ctrl+Z to undo.`);
  }, [confirm, doc, layout, onPage, page, say]);

  const update = useCallback((p: { role?: PageRole; print?: PrintRule }) => {
    if (layout) doc.commit(updatePage(layout, page, p));
  }, [doc, layout, page]);

  const order = useCallback((id: string, delta: number) => {
    const pg = layout?.pages[page];
    if (!layout || !pg) return;
    const ids = readingOrder(pg.blocks, pg.order).map((b) => b.id);
    doc.commit(moveInOrder(layout, page, ids, id, delta));
  }, [doc, layout, page]);

  const resetOrder = useCallback(() => {
    const pg = layout?.pages[page];
    if (!layout || !pg) return;
    const rest = { ...pg };
    delete rest.order;
    doc.commit({ ...layout, pages: layout.pages.map((x, i) => (i === page ? rest : x)) });
  }, [doc, layout, page]);

  const layoutPatch = useCallback((p: Partial<SheetLayout>) => {
    if (layout) doc.commit({ ...layout, ...p });
  }, [doc, layout]);

  return { add, duplicate, move, remove, update, order, resetOrder, layoutPatch };
}
