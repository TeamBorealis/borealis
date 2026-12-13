// Sheet layouts for the web mock (#87, spec §8, §10, §10.1, §11.2, §13): the built-in layouts the app ships
// (crates/borealis-sheet/layouts), the user's layouts in memory, import checks, the Classic switch, and the same TEMPORARY
// compose-preview and swap stand-ins as the backend until the engine's `compose_preview` / `adapt_swap` land.
import type { ExportResult, SheetPaper, SheetSettings } from "../types/settings";
import type {
  BlockReport, ComposedPreview, DesignInfo, LayoutBlock, LayoutConflict, LayoutImportResult, LayoutList, LayoutProblemInfo,
  LayoutSaved, LayoutSummary, SheetLayout, SwapOutcome, SwapSide, UnplacedBlockInfo,
} from "../types/sheetLayout";
import { apiError } from "./errors";
import { kindInfo, MOCK_BLOCK_KINDS } from "./sheet-catalogue";

const FILES: Record<string, SheetLayout> = import.meta.glob<SheetLayout>("../../../../crates/borealis-sheet/layouts/*.sheet-layout.json", { eager: true, import: "default" });
const BUILTIN_ORDER = ["builtin:borealis-2024", "builtin:borealis-2014", "builtin:compact", "builtin:classic", "builtin:blank"];
const BUILTINS: SheetLayout[] = BUILTIN_ORDER.map((id) => Object.values(FILES).find((l) => l.id === id)).filter((l): l is SheetLayout => !!l);

export const BOREALIS_ID = "builtin:borealis";
export const CLASSIC_ID = "builtin:classic";
const MISSING_NOTE = "Your default layout is not on this device, so the sheet uses Borealis.";
const MAX_FILE_BYTES = 256 * 1024;
const MAX_NAME = 80;

/** A new layout id (a UUID where the platform has one). */
const newId = (): string => (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function" ? crypto.randomUUID() : `layout-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`);
const clone = <T>(v: T): T => JSON.parse(JSON.stringify(v)) as T;
const isBuiltin = (id: string) => id.startsWith("builtin:");
const styleOf = (l: SheetLayout) => l.style ?? "borealis";

/** The built-in layout with this id; `builtin:borealis` picks the edition's Borealis layout. */
export function builtinLayout(id: string, edition: "2014" | "2024" = "2024"): SheetLayout | null {
  const want = id === BOREALIS_ID ? `builtin:borealis-${edition}` : id;
  const l = BUILTINS.find((x) => x.id === want);
  return l ? clone(l) : null;
}

/** Letter / A4 grid (§5): left 42, top 40, right 570 / 553, bottom 736 / 794, 6 pt gutters. */
export function cellRect(paper: SheetPaper, b: Pick<LayoutBlock, "x" | "y" | "w" | "h">) {
  const [right, bottom] = paper === "a4" ? [553, 794] : [570, 736];
  const col = (right - 42 + 6) / 12;
  const row = (bottom - 40) / 58;
  return { x: 42 + b.x * col, y: 40 + b.y * row, w: b.w * col - 6, h: b.h * row - 6 };
}

/** A block's arrangement: the stored one when its kind knows it, else the kind's default (the first). */
function effectiveArrangement(b: LayoutBlock): string | undefined {
  const arrangements = kindInfo(b.kind)?.arrangements ?? [];
  return arrangements.find((a) => a.id === b.arrangement)?.id ?? arrangements[0]?.id;
}

/**
 * Core kinds the layout shows nowhere (§11.3), as `core_kinds_left_out` in the engine: no block of the kind and no block
 * whose arrangement covers it (skills nested in the abilities, slots in a spell table).
 */
export function leavesOut(l: SheetLayout | null): string[] {
  if (!l) return [];
  const blocks = l.pages.flatMap((p) => p.blocks);
  const placed = (kind: string, arrangement?: string) => blocks.some((b) => b.kind === kind && (arrangement === undefined || effectiveArrangement(b) === arrangement));
  const spellTable = blocks.some((b) => b.kind === "spells" && effectiveArrangement(b) !== "by-level");
  const covered = (kind: string) => (kind === "skills" && placed("abilities", "nested")) || (kind === "slots" && spellTable);
  return MOCK_BLOCK_KINDS.filter((k) => k.core && !placed(k.id) && !covered(k.id)).map((k) => k.name);
}

export interface ClassicState { layout: string; classicReturn: string | null }

/** §10.1 Classic switch: on remembers the default and picks the newest Classic-style layout; off restores. */
export function classicTransition(s: ClassicState, on: boolean, isClassic: (id: string) => boolean, newestClassic: string | null, exists: (id: string) => boolean): ClassicState {
  if (on) return isClassic(s.layout) ? s : { layout: newestClassic ?? CLASSIC_ID, classicReturn: s.layout };
  if (!isClassic(s.layout)) return s;
  const back = s.classicReturn && exists(s.classicReturn) ? s.classicReturn : BOREALIS_ID;
  return { layout: back, classicReturn: null };
}

/** §10.1 picking from the list keeps the switch in step. */
export function defaultTransition(s: ClassicState, id: string, isClassic: (id: string) => boolean): ClassicState {
  if (!isClassic(id)) return { layout: id, classicReturn: null };
  return { layout: id, classicReturn: isClassic(s.layout) ? s.classicReturn : s.layout };
}

interface Stored { layout: SheetLayout; editedMs: number }

/** What the store needs from the mock API. */
export interface SheetLayoutHost {
  sheet(): SheetSettings;
  setSheet(patch: Partial<SheetSettings>): void;
}

export class MockSheetLayouts {
  private user = new Map<string, Stored>();
  private clock = 0;
  constructor(private host: SheetLayoutHost) {}

  private now(): number { this.clock = Math.max(Date.now(), this.clock + 1); return this.clock; }
  private exists(id: string): boolean { return id === BOREALIS_ID || !!builtinLayout(id) || this.user.has(id); }
  private find(id: string, edition: "2014" | "2024" = "2024"): SheetLayout | null { return builtinLayout(id, edition) ?? (this.user.has(id) ? clone(this.user.get(id)!.layout) : null); }
  private isClassic = (id: string): boolean => { const l = this.find(id); return !!l && styleOf(l) === "classic"; };

  private summary(id: string, l: SheetLayout, editedMs: number | null): LayoutSummary {
    return {
      id, name: l.name, description: l.description ?? "", author: l.author ?? "", builtin: isBuiltin(id), style: styleOf(l), edition: l.edition,
      thumbnail: l.pages.map((p) => ({ blocks: p.blocks.map((b) => ({ kind: b.kind, x: b.x, y: b.y, w: b.w, h: b.h })) })), editedMs,
    };
  }

  list(): LayoutList {
    const builtins = BUILTINS.filter((l) => l.id !== "builtin:borealis-2014").map((l) => (l.id === "builtin:borealis-2024" ? this.summary(BOREALIS_ID, l, null) : this.summary(l.id, l, null)));
    const mine = [...this.user.entries()].map(([id, s]) => this.summary(id, s.layout, s.editedMs)).sort((a, b) => a.name.localeCompare(b.name));
    const defaultId = this.host.sheet().layout;
    const missing = !this.exists(defaultId);
    const effectiveId = missing ? BOREALIS_ID : defaultId;
    const effective = this.find(effectiveId);
    return { layouts: [...builtins, ...mine], defaultId, effectiveId, classic: !!effective && styleOf(effective) === "classic", note: missing ? MISSING_NOTE : null, leavesOut: leavesOut(effective) };
  }

  read(id: string, edition: "2014" | "2024"): SheetLayout {
    const l = this.find(id, edition);
    if (!l) throw apiError("not_found", "This layout is not on this device.");
    return l;
  }

  save(layout: SheetLayout, saveAs: boolean): LayoutSaved {
    const problems = checkLayout(layout).filter((p) => p.action === "unplaced");
    if (problems.length) throw apiError("invalid_argument", problems.map((p) => p.message).join(" "));
    const builtin = isBuiltin(layout.id) ? builtinLayout(layout.id) : null;
    const copied = saveAs || isBuiltin(layout.id);
    const name = builtin && layout.name === builtin.name ? `${builtin.name} (edited)` : layout.name;
    const saved: SheetLayout = { ...clone(layout), id: copied ? newId() : layout.id, name: name.slice(0, MAX_NAME), createdWith: "1.6.0" };
    this.user.set(saved.id, { layout: saved, editedMs: this.now() });
    return { layout: clone(saved), copied, list: this.list() };
  }

  import(bytesBase64: string, onConflict?: LayoutConflict): LayoutImportResult {
    const { layout, problems } = parseLayout(bytesBase64);
    const unplaced: UnplacedBlockInfo[] = [];
    problems.filter((p) => p.action === "unplaced" && p.page !== null && p.block !== null).forEach((p) => unplaced.push({ page: p.page!, block: layout.pages[p.page!]!.blocks[p.block!]! }));
    const placed: SheetLayout = { ...layout, pages: layout.pages.map((pg) => ({ ...pg, blocks: pg.blocks.filter((b) => !unplaced.some((u) => u.block === b)) })) };
    const existing = this.user.get(placed.id);
    if (existing && !onConflict) {
      return { status: "conflict", layout: placed, summary: this.summary(placed.id, placed, null), problems, unplaced, existingName: existing.layout.name, list: this.list() };
    }
    let stored = placed;
    if (isBuiltin(placed.id) || (existing && onConflict === "keepBoth")) stored = { ...placed, id: newId(), name: existing ? this.freeName(placed.name) : placed.name };
    this.user.set(stored.id, { layout: stored, editedMs: this.now() });
    return { status: "imported", layout: clone(stored), summary: this.summary(stored.id, stored, null), problems, unplaced, existingName: existing?.layout.name ?? null, list: this.list() };
  }

  private freeName(name: string): string {
    const names = new Set([...this.user.values()].map((s) => s.layout.name));
    for (let n = 2; ; n += 1) if (!names.has(`${name} (${n})`)) return `${name} (${n})`;
  }

  export(id: string): ExportResult {
    const l = this.read(id, "2024");
    const stem = l.name.replace(/[\\/:*?"<>|]+/g, "_").trim() || "layout";
    const json = JSON.stringify(l, null, 2);
    return { fileName: `${stem}.sheet-layout.json`, mime: "application/json", path: null, dataBase64: btoa(unescape(encodeURIComponent(json))) };
  }

  delete(id: string): LayoutList {
    if (isBuiltin(id)) throw apiError("invalid_argument", "Built-in layouts cannot be deleted.");
    if (!this.user.delete(id)) throw apiError("not_found", "This layout is not on this device.");
    const s = this.host.sheet();
    if (s.layout === id) this.host.setSheet({ layout: BOREALIS_ID, classicReturn: null });
    else if (s.classicReturn === id) this.host.setSheet({ classicReturn: null });
    return this.list();
  }

  setDefault(id: string): LayoutList {
    if (!this.exists(id)) throw apiError("not_found", "This layout is not on this device.");
    const s = this.host.sheet();
    this.host.setSheet(defaultTransition({ layout: s.layout, classicReturn: s.classicReturn }, id, this.isClassic));
    return this.list();
  }

  setClassic(on: boolean): LayoutList {
    const s = this.host.sheet();
    const newest = [...this.user.entries()].filter(([, v]) => styleOf(v.layout) === "classic").sort((a, b) => b[1].editedMs - a[1].editedMs)[0]?.[0] ?? null;
    this.host.setSheet(classicTransition({ layout: this.exists(s.layout) ? s.layout : BOREALIS_ID, classicReturn: s.classicReturn }, on, this.isClassic, newest, (id) => this.exists(id)));
    return this.list();
  }
}

/** Check a layout against the grid rules (§8): inside the 12 x 58 grid, the 2 x 2 floor, no overlaps, unique ids. */
export function checkLayout(l: SheetLayout): LayoutProblemInfo[] {
  const out: LayoutProblemInfo[] = [];
  const ids = new Set<string>();
  l.pages.forEach((p, pi) => p.blocks.forEach((b, bi) => {
    const name = kindInfo(b.kind)?.name ?? "Unknown block";
    const at = { page: pi, block: bi, action: "unplaced" as const };
    const whole = [b.x, b.y, b.w, b.h].every(Number.isInteger);
    if (ids.has(b.id)) out.push({ ...at, message: `Page ${pi + 1}: the block id "${b.id.slice(0, 30)}" is used twice.` });
    ids.add(b.id);
    if (!whole || b.x < 0 || b.y < 0 || b.x + b.w > 12 || b.y + b.h > 58) out.push({ ...at, message: `Page ${pi + 1}: ${name} lies outside the grid.` });
    else if (b.w < 2 || b.h < 2) out.push({ ...at, message: `Page ${pi + 1}: ${name} is smaller than 2 x 2.` });
    else {
      const o = p.blocks.slice(0, bi).find((x) => b.x < x.x + x.w && x.x < b.x + b.w && b.y < x.y + x.h && x.y < b.y + b.h);
      if (o) out.push({ ...at, message: `Page ${pi + 1}: ${name} overlaps ${kindInfo(o.kind)?.name ?? "a block"}.` });
    }
  }));
  return out;
}

const bad = (message: string) => apiError("invalid_argument", message);

/** `parse_layout` for the mock: size, JSON, format, version, shape, then the grid rules. */
export function parseLayout(bytesBase64: string): { layout: SheetLayout; problems: LayoutProblemInfo[] } {
  let text: string;
  try { text = decodeURIComponent(escape(atob(bytesBase64))); } catch { throw bad("This file is not a layout: it is not valid JSON (unreadable bytes)."); }
  if (text.length > MAX_FILE_BYTES) throw bad("The layout file is larger than 256 KB.");
  let v: unknown;
  try { v = JSON.parse(text); } catch (e) { throw bad(`This file is not a layout: it is not valid JSON (${(e as Error).message}).`); }
  const o = v as Partial<SheetLayout> | null;
  if (!o || typeof o !== "object" || o.format !== "borealis.sheet-layout") throw bad("This file is not a Borealis sheet layout.");
  if (typeof o.version !== "number" || o.version < 1) throw bad(`This layout has an unknown version (${String(o.version)}).`);
  if (o.version > 1) throw bad("This layout was made with a newer Borealis. Update to use it.");
  if (/"(href|src|url|script|design)"\s*:/i.test(text)) throw bad("Layouts can't contain designs, pictures, links or scripts.");
  if (!Array.isArray(o.pages) || typeof o.id !== "string" || typeof o.name !== "string") throw bad("The layout file is damaged: missing id, name or pages.");
  if (o.pages.length === 0) throw bad("The layout has no pages.");
  if (o.pages.length > 12) throw bad("The layout has more than 12 pages.");
  const problems: LayoutProblemInfo[] = [];
  const name = o.name.replace(/\p{Cc}/gu, "").trim();
  if (name.length > MAX_NAME) problems.push({ page: null, block: null, action: "adjusted", message: "The name was shortened to 80 characters." });
  const layout: SheetLayout = {
    ...(o as SheetLayout), name: name.slice(0, MAX_NAME) || "Imported layout", edition: o.edition ?? "any",
    grid: o.grid ?? { columns: 12, rows: 58 }, text: o.text ?? { base: 7.4, min: 5.8 }, continuation: o.continuation ?? { columns: 2 },
  };
  return { layout, problems: [...problems, ...checkLayout(layout)] };
}

/* ---------- TEMPORARY engine stand-ins (same as the backend until compose_preview / adapt_swap land) ---------- */

/** One empty page per designed page, one report per block with its rectangle and no fit data. */
export function provisionalPreview(layout: SheetLayout, paper: SheetPaper, info: DesignInfo): ComposedPreview {
  const blocks: BlockReport[] = layout.pages.flatMap((p, pi) => p.blocks.map((b) => ({
    page: pi, blockId: b.id, rect: cellRect(paper, b), arrangement: b.arrangement ?? kindInfo(b.kind)?.arrangements[0]?.id ?? "",
    fittedSize: b.fit?.base ?? layout.text.base, placed: 0, overflow: 0, continuesOn: null, printedWholeOn: null, warnings: [],
  })));
  return {
    pages: layout.pages.map((_, i) => ({ html: "", kind: "designed", index: i, number: i + 1 })), blocks, notOnSheet: leavesOut(layout),
    pageCount: layout.pages.length, design: { id: info.design.id, name: info.design.label, reason: info.reason }, inkUse: info.inkUse, provisional: true,
  };
}

/** Exchange two blocks' rectangles exactly and keep their arrangements. */
export function provisionalSwap(layout: SheetLayout, page: number, a: string, b: string): SwapOutcome {
  const pg = layout.pages[page];
  const ba = pg?.blocks.find((x) => x.id === a);
  const bb = pg?.blocks.find((x) => x.id === b);
  if (!pg || !ba || !bb || a === b) throw apiError("invalid_argument", "Choose two different blocks of the same page to swap.");
  const rect = (x: LayoutBlock) => ({ x: x.x, y: x.y, w: x.w, h: x.h });
  const next: SheetLayout = { ...clone(layout), pages: layout.pages.map((p, i) => (i !== page ? clone(p) : {
    ...clone(p), blocks: p.blocks.map((x) => (x.id === a ? { ...clone(x), ...rect(bb) } : x.id === b ? { ...clone(x), ...rect(ba) } : clone(x))),
  })) };
  const side = (x: LayoutBlock): SwapSide => {
    const arr = x.arrangement ?? kindInfo(x.kind)?.arrangements[0]?.id ?? "";
    return { blockId: x.id, arrangement: arr, arrangementName: kindInfo(x.kind)?.arrangements.find((r) => r.id === arr)?.name ?? arr, changed: false, fits: null, fittedSize: null, overflow: 0 };
  };
  return { layout: next, a: side(ba), b: side(bb), provisional: true };
}
