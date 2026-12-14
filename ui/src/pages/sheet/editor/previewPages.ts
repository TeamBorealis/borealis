/**
 * Finding the editor's pages in the engine's compose preview (§11.1, §13). The engine numbers what printed: designed page
 * `index` counts only the layout pages that printed (a `has-content` page with nothing on it is skipped), and each block
 * report names its layout page by id. So a layout page is matched to its preview page through its blocks' reports, and
 * by position when every layout page printed.
 */
import type { BlockReport, ComposedPreview, PreviewPage, SheetLayout } from "../../../api/contract";

const designedPages = (preview: ComposedPreview): PreviewPage[] => preview.pages.filter((p) => p.kind.type === "designed");

/** The engine's designed index (`kind.index`) of a layout page, or null when the page did not print. */
export function designedIndexOf(preview: ComposedPreview | null, layout: SheetLayout | null, pageIndex: number): number | null {
  const page = layout?.pages[pageIndex];
  if (!preview || !layout || !page) return null;
  const designed = designedPages(preview);
  const number = preview.blocks.find((r) => r.pageId === page.id)?.page;
  const byReport = number === undefined ? undefined : designed.find((p) => p.number === number);
  if (byReport && byReport.kind.type === "designed") return byReport.kind.index;
  if (designed.length === layout.pages.length) return pageIndex;
  return null;
}

/** The preview page of a layout page, or null when it did not print (or there is no preview yet). */
export function designedPage(preview: ComposedPreview | null, layout: SheetLayout | null, pageIndex: number): PreviewPage | null {
  const k = designedIndexOf(preview, layout, pageIndex);
  if (k === null || !preview) return null;
  return designedPages(preview).find((p) => p.kind.type === "designed" && p.kind.index === k) ?? null;
}

/** The continuation pages the engine made after a layout page. */
export function continuationsOf(preview: ComposedPreview | null, layout: SheetLayout | null, pageIndex: number): PreviewPage[] {
  const k = designedIndexOf(preview, layout, pageIndex);
  if (k === null || !preview) return [];
  return preview.pages.filter((p) => p.kind.type === "continuation" && p.kind.index === k);
}

/** The printed page number a continuation page follows. */
export function continuedFrom(preview: ComposedPreview | null, cont: PreviewPage): number | null {
  if (!preview || cont.kind.type !== "continuation") return null;
  const k = cont.kind.index;
  return designedPages(preview).find((p) => p.kind.type === "designed" && p.kind.index === k)?.number ?? null;
}

/** The reports of the blocks on a layout page, by block id. */
export function reportsOf(preview: ComposedPreview | null, layout: SheetLayout | null, pageIndex: number): Map<string, BlockReport> {
  const id = layout?.pages[pageIndex]?.id;
  if (!preview || id === undefined) return new Map();
  return new Map(preview.blocks.filter((r) => r.pageId === id).map((r) => [r.blockId, r]));
}

/**
 * The page a block continues on for its ↪ chip and the status line, or null: nothing continues, or it goes on in a block of
 * its own page (the next column of a chain), which is not news. A block printed in full elsewhere names that page.
 */
export function continuesOn(report: BlockReport | undefined): number | null {
  if (!report) return null;
  if (report.printedWholeOn !== null) return report.printedWholeOn;
  if (report.overflow <= 0 || report.continuesOn === report.page) return null;
  return report.continuesOn;
}

/** True when the rest of a block goes on in another block of its own page. */
export function goesOnHere(report: BlockReport | undefined): boolean {
  return !!report && report.printedWholeOn === null && report.overflow > 0 && report.continuesOn === report.page;
}
