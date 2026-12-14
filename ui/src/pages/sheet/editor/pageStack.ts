/**
 * The pages the editor stacks in its pane and lists in its rail (§11 redesign): every layout page in order, each followed
 * by the continuation pages the engine made for it, numbered as they print. A layout page a print rule skipped has no
 * printed number. Card pages are not shown (they are not part of the layout); the status line counts them.
 */
import type { ComposedPreview, SheetLayout } from "../../../api/contract";
import { continuationsOf, designedPage } from "./previewPages";

export interface StackPage {
  /** Stable React key. */
  key: string;
  kind: "designed" | "continuation";
  /** The layout page this is (a continuation: the layout page it continues). */
  index: number;
  /** Printed page number, or null when the page does not print (or there is no preview yet and it is a continuation). */
  number: number | null;
  /** The engine's HTML of the page ("" before the first preview, or when it did not print). */
  html: string;
  /** A continuation page: the printed number of the page it continues. */
  from: number | null;
}

/** The stacked pages, in print order. Before the first preview the layout pages are numbered 1, 2, 3. */
export function stackPages(preview: ComposedPreview | null, layout: SheetLayout | null): StackPage[] {
  if (!layout) return [];
  const out: StackPage[] = [];
  layout.pages.forEach((pg, i) => {
    const designed = designedPage(preview, layout, i);
    const number = preview ? designed?.number ?? null : i + 1;
    out.push({ key: pg.id, kind: "designed", index: i, number, html: designed?.html ?? "", from: null });
    for (const c of continuationsOf(preview, layout, i)) {
      out.push({ key: `${pg.id}~${c.number}`, kind: "continuation", index: i, number: c.number, html: c.html, from: number });
    }
  });
  return out;
}

/** The rail's name of a page: "Page 2", "Page 3, continues page 2 (automatic, read-only)", "Page 4 of the layout, not printed". */
export function railLabel(p: StackPage): string {
  if (p.kind === "continuation") return `Page ${p.number ?? "?"}, continues page ${p.from ?? "?"} (automatic, read-only)`;
  if (p.number === null) return `Layout page ${p.index + 1}, not printed (nothing to print)`;
  return `Page ${p.number}`;
}

/** The quiet line above a page in the stack, or null: continuation pages and pages that do not print say what they are. */
export function gapLine(p: StackPage): string | null {
  if (p.kind === "continuation") return `Page ${p.number ?? "?"} · continues page ${p.from ?? "?"} (automatic)`;
  if (p.number === null) return "Not printed: nothing to print on this page";
  return null;
}
