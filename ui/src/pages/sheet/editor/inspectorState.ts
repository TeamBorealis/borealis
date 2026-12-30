/**
 * What a block's bar and More show (§11 redesign, §11.2.8, §7): its text sizes clamped to the catalogue ranges, the < 6 pt
 * warning, the fit status from its report, and a better-fitting arrangement to offer when it is below comfortable size.
 */
import type { ArrangementInfo, BlockReport, LayoutBlock, LayoutCatalogue, SheetLayout } from "../../../api/contract";
import { arrangementOf, comfortableSize, kindOf } from "./layoutOps";
import { FEATURE_GROUPS } from "./palette";
import { goesOnHere } from "./previewPages";

export interface FitValues {
  shrink: boolean;
  base: number;
  min: number;
}

const round1 = (v: number) => Math.round(v * 10) / 10;

export function clamp(v: number, [lo, hi]: readonly [number, number]): number {
  return round1(Math.min(hi, Math.max(lo, v)));
}

/** The sizes the smallest text may be set to. */
export const minRange = (cat: LayoutCatalogue | null): [number, number] => cat?.grid.minRange ?? [3, 8];

/** A block's text sizes: its own, else the layout's, clamped to the allowed ranges (§8). */
export function fitValues(layout: SheetLayout, b: LayoutBlock, cat: LayoutCatalogue | null): FitValues {
  const base = cat?.grid.baseRange ?? [6, 10];
  const min = minRange(cat);
  return {
    shrink: b.fit?.shrink !== false,
    base: clamp(b.fit?.base ?? layout.text.base, base),
    min: clamp(b.fit?.min ?? layout.text.min, min),
  };
}

/** "Below 6 pt may be hard to read in print." when the smallest allowed size is under the warning size (§7.4). */
export function smallTextWarning(minSize: number, cat: LayoutCatalogue | null): string | null {
  return minSize < (cat?.grid.textWarn ?? 6) - 1e-6 ? "Below 6 pt may be hard to read in print." : null;
}

/**
 * The text fit that lets a block shrink as far as it can, when it does not hold its content and may still shrink further
 * (GitHub #142); null otherwise.
 */
export function shrinkFurther(r: BlockReport | undefined, fit: FitValues, cat: LayoutCatalogue | null): Pick<FitValues, "shrink" | "min"> | null {
  if (!r || goesOnHere(r) || (r.overflow === 0 && r.printedWholeOn === null)) return null;
  const least = minRange(cat)[0];
  return fit.shrink && fit.min <= least + 1e-6 ? null : { shrink: true, min: least };
}

/** The short fit status at the top of More: "Fits at 7.4 pt", "3 continue on page 2 at 6.0 pt", "Too small: ...". */
export function fitStatus(r: BlockReport | undefined, fit: FitValues): { text: string; tone: "ok" | "warn" | "bad" } | null {
  if (!r) return null;
  if (r.printedWholeOn !== null) return { text: `Too small: prints in full on page ${r.printedWholeOn}`, tone: "bad" };
  if (goesOnHere(r)) return { text: `Goes on in the next block at ${r.fittedSize.toFixed(1)} pt`, tone: "ok" };
  if (r.overflow > 0) return { text: `${r.overflow} continue on page ${r.continuesOn ?? "?"} at ${r.fittedSize.toFixed(1)} pt`, tone: "warn" };
  return { text: r.fittedSize < fit.base - 1e-6 ? `Fits, shrunk to ${r.fittedSize.toFixed(1)} pt` : `Fits at ${r.fittedSize.toFixed(1)} pt`, tone: "ok" };
}

/** Arrangements of the layout's family (Classic ones in a Classic-style layout), or all when the kind has none there. */
export function familyArrangements(layout: SheetLayout, b: LayoutBlock, cat: LayoutCatalogue | null): ArrangementInfo[] {
  const all = kindOf(cat, b.kind)?.arrangements ?? [];
  const classic = layout.style === "classic";
  const fam = all.filter((a) => a.classic === classic);
  return fam.length ? fam : all;
}

/**
 * The one-click suggestion of §11.2.8: when the block is below its arrangement's comfortable size, the first arrangement
 * of the family whose comfortable size fits the block. Null when it already fits or nothing does better.
 */
export function betterArrangement(layout: SheetLayout, b: LayoutBlock, cat: LayoutCatalogue | null): ArrangementInfo | null {
  const c = comfortableSize(cat, b);
  if (!c || (b.w >= c.w && b.h >= c.h)) return null;
  const current = arrangementOf(cat, b);
  return familyArrangements(layout, b, cat).find((a) => a.id !== current && a.w <= b.w && a.h <= b.h) ?? null;
}

/** Kind options the inspector offers (§6: "follow my sheet settings" defaults). */
export interface KindOption {
  key: string;
  label: string;
  choices: { value: string; label: string }[];
  /** Stored as a number. */
  numeric?: boolean;
  fallback: string;
}

const SPACING: KindOption = { key: "spacing", label: "Space between entries", fallback: "normal", choices: [{ value: "normal", label: "Normal" }, { value: "tight", label: "Tight" }] };
const COLUMNS: KindOption = { key: "columns", label: "Text columns", numeric: true, fallback: "1", choices: [1, 2, 3].map((n) => ({ value: String(n), label: String(n) })) };

export function kindOptions(kind: string): KindOption[] {
  switch (kind) {
    case "abilities":
      return [{ key: "bigNumber", label: "Big number", fallback: "setting", choices: [{ value: "setting", label: "Follow my sheet settings" }, { value: "modifier", label: "Modifier" }, { value: "score", label: "Score" }] }];
    case "skills":
      return [{ key: "sort", label: "Order", fallback: "name", choices: [{ value: "name", label: "By name" }, { value: "ability", label: "By ability" }] }];
    case "features":
      return [{ key: "groups", label: "Shows", fallback: "all", choices: [...FEATURE_GROUPS] }, COLUMNS, SPACING, { key: "style", label: "Text style", fallback: "setting", choices: [{ value: "setting", label: "Follow my sheet settings" }, { value: "formatted", label: "Formatted" }, { value: "plain", label: "Plain (typeable)" }] }];
    case "spells":
      return [COLUMNS, { key: "unprepared", label: "Unprepared spells", fallback: "setting", choices: [{ value: "setting", label: "Follow my sheet settings" }, { value: "show", label: "Show" }, { value: "hide", label: "Leave out" }] }];
    case "actions":
      return [COLUMNS, SPACING];
    case "equipment":
    case "senses":
      return [COLUMNS];
    case "story":
      return [COLUMNS, { key: "source", label: "Shows", fallback: "backstory", choices: [{ value: "backstory", label: "Backstory" }, { value: "allies", label: "Allies & organisations" }, { value: "treasure", label: "Treasure" }, { value: "quest", label: "Quest items" }] }];
    default:
      return [];
  }
}

/** The value an option has on a block (its own, else the fallback), as a string for a select. */
export function optionValue(b: LayoutBlock, o: KindOption): string {
  const v = b.options?.[o.key];
  return v === undefined || v === null ? o.fallback : String(v);
}
