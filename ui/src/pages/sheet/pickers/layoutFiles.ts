import type { Api } from "../../../api/contract";
import type { LayoutImportResult } from "../../../api/types/sheetLayout";
import { fileToBase64 } from "../../../lib/files";

/** Layout files (§8, U13): `<name>.sheet-layout.json`. */
export const LAYOUT_FILE_ACCEPT = ".json,application/json";
export const isLayoutFileName = (name: string): boolean => /\.sheet-layout\.json$/i.test(name.trim());

/** What the import did, for a toast: name, adjustments and blocks taken off. */
export function importSummary(r: LayoutImportResult): string {
  const head = `Imported "${r.layout.name}" to My layouts.`;
  const n = r.unplaced.length;
  const moved = n ? ` ${n} ${n === 1 ? "block breaks" : "blocks break"} the grid rules and ${n === 1 ? "was" : "were"} left off.` : "";
  const fixed = r.problems.filter((p) => p.action === "adjusted").length;
  return `${head}${moved}${fixed ? ` ${fixed} ${fixed === 1 ? "value was" : "values were"} adjusted.` : ""}`;
}

/**
 * A layout file opened with Borealis or dropped on the window (§10): imported to My layouts. With no one to ask, a layout
 * with the same id already here is kept and the file is added beside it ("Keep both" never loses a layout).
 */
export async function importLayoutFile(api: Api, file: File): Promise<string> {
  const bytesBase64 = await fileToBase64(file);
  const first = await api.importLayout({ bytesBase64, fileName: file.name });
  const r = first.status === "conflict" ? await api.importLayout({ bytesBase64, fileName: file.name, onConflict: "keepBoth" }) : first;
  return importSummary(r);
}
