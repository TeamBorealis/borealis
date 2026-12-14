/**
 * The editor's one quiet status line (§11 redesign): shown only when it says something (more than one page prints,
 * something continues, or something is missing). It agrees with the rail: the rail shows the sheet's own pages, and the
 * line counts the card pages after them separately.
 */
import type { ComposedPreview } from "../../../api/contract";
import { continuesOn, goesOnHere } from "./previewPages";

const plural = (n: number, one: string, many: string): string => `${n} ${n === 1 ? one : many}`;

/** "2", "2 and 4", "2, 4 and 6". */
export function pageList(numbers: readonly number[]): string {
  if (numbers.length <= 1) return numbers.join("");
  return `${numbers.slice(0, -1).join(", ")} and ${numbers[numbers.length - 1]}`;
}

/** "Prints 3 pages", "Prints 1 page + 7 card pages", or null for one page and no cards. */
export function printsText(preview: ComposedPreview): string | null {
  const sheet = preview.sheetPageCount;
  const cards = preview.cardPageCount;
  if (cards > 0) return `Prints ${plural(sheet, "page", "pages")} + ${plural(cards, "card page", "card pages")}`;
  return sheet > 1 ? `Prints ${sheet} pages` : null;
}

/** "2 blocks continue on page 2", or null when everything fits on its own page (going on in the next column is not news). */
export function continuesText(preview: ComposedPreview): string | null {
  const over = preview.blocks.filter((b) => (b.overflow > 0 || b.printedWholeOn !== null) && !goesOnHere(b));
  if (!over.length) return null;
  const pages = [...new Set(over.map(continuesOn).filter((n): n is number => n !== null))].sort((a, b) => a - b);
  const where = pages.length ? ` on ${pages.length === 1 ? "page" : "pages"} ${pageList(pages)}` : " on another page";
  return `${plural(over.length, "block continues", "blocks continue")}${where}`;
}

/** The whole line, or null when there is nothing to say. */
export function statusLine(preview: ComposedPreview | null, notOnSheet: readonly string[]): string | null {
  const parts = [
    preview ? printsText(preview) : null,
    preview ? continuesText(preview) : null,
    notOnSheet.length ? `Not on the sheet: ${notOnSheet.join(", ")}` : null,
  ].filter((x): x is string => x !== null);
  return parts.length ? parts.join(" · ") : null;
}
