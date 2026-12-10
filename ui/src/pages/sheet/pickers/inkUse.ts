import type { InkUse } from "../../../api/types/sheetLayout";

/** Art amount tick marks (§9.9): 0, 45 (the default) and 100. */
export const ART_TICKS: readonly { value: number; label: string }[] = [
  { value: 0, label: "Plain" },
  { value: 45, label: "Today's look" },
  { value: 100, label: "Rich" },
];

/** The art amount new characters get (U19). */
export const DEFAULT_ART_AMOUNT = 45;

/** Shown instead of the art slider while the Classic layout is in use (§9.10). */
export const CLASSIC_ART_TEXT = "Classic: black and white";

/** The print-cost hint (§9.9, U22): "Ink use: low (about 3% of the page)"; the editor adds the PDF size. */
export function inkUseLine(u: InkUse, withKb = false): string {
  const line = `Ink use: ${u.tier} (about ${Math.round(u.percent)}% of the page)`;
  return withKb ? `${line}, adds about ${Math.round(u.pdfKb)} kB to the PDF` : line;
}

/** Clamp to a whole 0-100 amount. */
export function clampArt(v: number): number {
  return Math.max(0, Math.min(100, Math.round(Number.isFinite(v) ? v : 0)));
}
