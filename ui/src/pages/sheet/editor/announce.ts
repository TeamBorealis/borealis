/**
 * Every text the layout editor shows in toasts and speaks in its live region (spec §11.2, §11.3, §15). Spoken texts say
 * "and" for "&", "point" for "pt" and drop the arrows, so a screen reader reads them naturally.
 */
import type { DesignInfo, SwapOutcome, SwapSide } from "../../../api/contract";
import type { CellRect } from "./geometry";

/** A visible text made speakable. */
export function spoken(text: string): string {
  return text
    .replace(/\s*&\s*/g, " and ")
    .replace(/→\s*/g, "")
    .replace(/⇄\s*/g, "")
    .replace(/(\d)\s*pt\b/g, "$1 point")
    .replace(/\s{2,}/g, " ")
    .trim();
}

const at = (r: CellRect) => `column ${r.x + 1}, row ${r.y + 1}. ${r.w} by ${r.h} cells.`;

/** "Skills moved to column 5, row 12. 6 by 11 cells." */
export function movedText(name: string, r: CellRect): string {
  return spoken(`${name} moved to ${at(r)}`);
}

/** "Skills resized to column 5, row 12. 6 by 12 cells." */
export function resizedText(name: string, r: CellRect): string {
  return spoken(`${name} resized at ${at(r)}`);
}

/** "Skills added at column 1, row 1. 3 by 20 cells." */
export function addedText(name: string, r: CellRect): string {
  return spoken(`${name} added at ${at(r)}`);
}

export type Refusal = "outside" | "floor" | "overlap";

/** "Cannot move: overlaps Vitals. Alt+arrow swaps them." */
export function cannotText(action: "move" | "resize", reason: Refusal, otherName?: string): string {
  if (reason === "overlap") return spoken(`Cannot ${action}: overlaps ${otherName ?? "another block"}. Alt+arrow swaps them.`);
  if (reason === "floor") return `Cannot ${action}: a block is at least 2 by 2 cells.`;
  return `Cannot ${action}: that is outside the page.`;
}

/** The label of a refused ghost while dragging: "Overlaps Vitals (point at it to swap)". */
export function refusedGhostText(reason: Refusal, otherName?: string, moving = true): string {
  if (reason === "overlap") return `Overlaps ${otherName ?? "another block"}${moving ? " (point at it to swap)" : ""}`;
  if (reason === "floor") return "Smaller than 2 × 2";
  return "Outside the page";
}

export function noNeighbourText(): string {
  return "No block in that direction.";
}

/**
 * The note on one side of a swap: "→ name, hit, damage, fits" / "→ 3 columns, text 7.2 pt" / "+22 continue on an extra page".
 * Without measurements (the provisional engine) it names the arrangement the block keeps.
 */
export function swapNote(side: SwapSide, baseSize?: number): string {
  const parts: string[] = [];
  if (side.changed) parts.push(`→ ${side.arrangementName.toLowerCase()}`);
  else if (side.fits === null) parts.push(side.arrangementName.toLowerCase());
  if (side.overflow > 0) parts.push(`+${side.overflow} continue on an extra page`);
  else if (side.fittedSize !== null && baseSize !== undefined && side.fittedSize < baseSize - 1e-6) parts.push(`text ${side.fittedSize.toFixed(1)} pt`);
  else if (side.fits === true) parts.push("fits");
  else if (side.fits === false) parts.push("too small, printed in full on an extra page");
  return parts.join(", ");
}

/** The ghost label of the dragged block A: "⇄ Weapons & damage cantrips: → name, hit, damage, fits". */
export function swapGhostA(name: string, side: SwapSide, base?: number): string {
  return `⇄ ${name}: ${swapNote(side, base)}`;
}

export function swapGhostB(name: string, side: SwapSide, base?: number): string {
  return `${name}: ${swapNote(side, base)}`;
}

/** The toast after a swap: "Swapped Weapons & damage cantrips (→ name, hit, damage, fits) and Skills (→ 3 columns, text 7.2 pt)." */
export function swappedToast(aName: string, bName: string, o: SwapOutcome, baseA?: number, baseB?: number): string {
  return `Swapped ${aName} (${swapNote(o.a, baseA)}) and ${bName} (${swapNote(o.b, baseB)}).`;
}

/** The spoken form: "Swapped Weapons and damage cantrips (name, hit, damage, fits) and Skills (3 columns, text 7.2 point)." */
export function swappedText(aName: string, bName: string, o: SwapOutcome, baseA?: number, baseB?: number): string {
  return spoken(swappedToast(aName, bName, o, baseA, baseB));
}

/** "Features and traits removed. Ctrl+Z to undo." */
export function removedText(name: string): string {
  return spoken(`${name} removed. Ctrl+Z to undo.`);
}

/**
 * The removal toast (§11.3): what will no longer print, or that the content still shows in another block.
 * `placed` is the number of entries the block printed (from its report), when known.
 */
export function removedToast(name: string, stillShown: boolean, placed?: number): string {
  if (stillShown) return `Removed ${name}. Its content still shows in another block.`;
  if (placed && placed > 0) return `Removed ${name}. ${placed} ${placed === 1 ? "entry" : "entries"} will no longer print.`;
  return `Removed ${name}. Its content will no longer print.`;
}

/** "Design: Wizard, Evoker expansion." (§15) */
export function designText(info: DesignInfo): string {
  const d = info.design;
  if (d.kind === "expansion") {
    const [cls, sub] = d.label.split(" · ");
    return `Design: ${sub ? `${cls}, ${sub}` : d.name} expansion.`;
  }
  return `Design: ${d.label || d.name}.`;
}

/** The design's short label for the status bar and toolbar: "Wizard · Evoker expansion". */
export function designLabel(info: DesignInfo | null): string {
  if (!info) return "";
  return info.design.kind === "expansion" ? `${info.design.label} expansion` : info.design.label || info.design.name;
}
