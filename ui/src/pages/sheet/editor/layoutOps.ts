/**
 * Immutable edits of a sheet layout (spec §8, §11). Every function returns a new layout and leaves its input untouched,
 * so the undo stack can keep plain snapshots.
 */
import type {
  BlockKindInfo,
  LayoutBlock,
  LayoutCatalogue,
  LayoutPage,
  SheetLayout,
} from "../../../api/contract";
import type { CellRect } from "./geometry";
import { baseKind, entryOf, SINGLE_GROUPS, variantName, variantOptions } from "./palette";

/** The catalogue kind of a block, or of an entry of the Add block list. */
export function kindOf(cat: LayoutCatalogue | null, kind: string): BlockKindInfo | undefined {
  return cat?.kinds.find((k) => k.id === baseKind(kind));
}

/** The kind's display name; an unknown kind (made by a newer Borealis) says so (§8). */
export function kindName(cat: LayoutCatalogue | null, kind: string): string {
  return variantName(kind) ?? kindOf(cat, kind)?.name ?? "Unknown block (needs a newer Borealis)";
}

/** A placed block's name: its kind's, or the group of features it shows. */
export const blockName = (cat: LayoutCatalogue | null, b: LayoutBlock): string => kindName(cat, entryOf(b));

/** The block's arrangement id: its own, else the kind's default. */
export function arrangementOf(cat: LayoutCatalogue | null, b: LayoutBlock): string {
  return b.arrangement ?? kindOf(cat, b.kind)?.arrangements[0]?.id ?? "";
}

export function arrangementName(cat: LayoutCatalogue | null, kind: string, arrangement: string): string {
  return kindOf(cat, kind)?.arrangements.find((a) => a.id === arrangement)?.name ?? arrangement;
}

/** Comfortable size of the block's arrangement, in cells. */
export function comfortableSize(cat: LayoutCatalogue | null, b: LayoutBlock): { w: number; h: number } | null {
  const a = kindOf(cat, b.kind)?.arrangements.find((x) => x.id === arrangementOf(cat, b));
  return a ? { w: a.w, h: a.h } : null;
}

/** The heading the block prints: its own title, the kind's default, or null when hidden / none. */
export function titleOf(cat: LayoutCatalogue | null, b: LayoutBlock): string | null {
  if (b.title === null) return null;
  if (typeof b.title === "string") return b.title;
  return variantName(entryOf(b)) ?? kindOf(cat, b.kind)?.title ?? null;
}

export function frameOf(cat: LayoutCatalogue | null, b: LayoutBlock): string {
  return b.frame ?? kindOf(cat, b.kind)?.frame ?? "open";
}

export function findBlock(layout: SheetLayout, id: string): { block: LayoutBlock; page: number } | null {
  for (let p = 0; p < layout.pages.length; p++) {
    const block = layout.pages[p]!.blocks.find((b) => b.id === id);
    if (block) return { block, page: p };
  }
  return null;
}

function withPage(layout: SheetLayout, page: number, fn: (p: LayoutPage) => LayoutPage): SheetLayout {
  return { ...layout, pages: layout.pages.map((p, i) => (i === page ? fn(p) : p)) };
}

export function updateBlock(layout: SheetLayout, page: number, id: string, patch: Partial<LayoutBlock>): SheetLayout {
  return withPage(layout, page, (p) => ({ ...p, blocks: p.blocks.map((b) => (b.id === id ? { ...b, ...patch } : b)) }));
}

export function setRect(layout: SheetLayout, page: number, id: string, r: CellRect): SheetLayout {
  return updateBlock(layout, page, id, { x: r.x, y: r.y, w: r.w, h: r.h });
}

export function removeBlock(layout: SheetLayout, page: number, id: string): SheetLayout {
  return withPage(layout, page, (p) => {
    const next: LayoutPage = { ...p, blocks: p.blocks.filter((b) => b.id !== id) };
    if (p.order) next.order = p.order.filter((x) => x !== id);
    return next;
  });
}

export function addBlock(layout: SheetLayout, page: number, block: LayoutBlock): SheetLayout {
  return withPage(layout, page, (p) => ({ ...p, blocks: [...p.blocks, block], ...(p.order ? { order: [...p.order, block.id] } : {}) }));
}

function allIds(layout: SheetLayout): Set<string> {
  return new Set(layout.pages.flatMap((p) => [p.id, ...p.blocks.map((b) => b.id)]));
}

/** A fresh block id like `p1-skills-2`, unique in the layout. */
export function newBlockId(layout: SheetLayout, page: number, kind: string): string {
  const used = allIds(layout);
  const base = `${layout.pages[page]?.id ?? "p"}-${kind}`;
  if (!used.has(base)) return base;
  for (let n = 2; ; n++) if (!used.has(`${base}-${n}`)) return `${base}-${n}`;
}

function newPageId(layout: SheetLayout): string {
  const used = allIds(layout);
  for (let n = layout.pages.length + 1; ; n++) if (!used.has(`p${n}`)) return `p${n}`;
}

/** A new block of a kind at its default arrangement (new blocks start at their comfortable size, §6); `entry` is its Add block entry. */
export function newBlock(layout: SheetLayout, page: number, kind: BlockKindInfo, r: CellRect, entry: string = kind.id): LayoutBlock {
  const options = variantOptions(entry);
  return { id: newBlockId(layout, page, kind.id), kind: kind.id, x: r.x, y: r.y, w: r.w, h: r.h, arrangement: kind.arrangements[0]?.id, ...(options ? { options } : {}) };
}

/** Add a page after the last one: role "other", printed always, with a slim header. */
export function addPage(layout: SheetLayout, header: BlockKindInfo | undefined): SheetLayout {
  const id = newPageId(layout);
  const blocks: LayoutBlock[] = header ? [{ id: `${id}-header`, kind: header.id, x: 0, y: 0, w: 12, h: 3, arrangement: header.arrangements.find((a) => a.id === "slim")?.id ?? header.arrangements[0]?.id }] : [];
  return { ...layout, pages: [...layout.pages, { id, role: "other", print: "always", blocks }] };
}

/** Duplicate a page right after itself, with new page and block ids. */
export function duplicatePage(layout: SheetLayout, page: number): SheetLayout {
  const src = layout.pages[page];
  if (!src) return layout;
  const id = newPageId(layout);
  const rename = new Map(src.blocks.map((b) => [b.id, `${id}-${b.id.replace(/^p\d+-/, "")}`]));
  const copy: LayoutPage = {
    ...src,
    id,
    blocks: src.blocks.map((b) => ({ ...b, id: rename.get(b.id)! })),
    ...(src.order ? { order: src.order.map((x) => rename.get(x) ?? x) } : {}),
  };
  const pages = [...layout.pages];
  pages.splice(page + 1, 0, copy);
  return { ...layout, pages };
}

export function removePage(layout: SheetLayout, page: number): SheetLayout {
  if (layout.pages.length < 2) return layout;
  return { ...layout, pages: layout.pages.filter((_, i) => i !== page) };
}

/** Move a page by `delta` places (reorder); out-of-range moves change nothing. */
export function movePage(layout: SheetLayout, page: number, delta: number): SheetLayout {
  const to = page + delta;
  if (to < 0 || to >= layout.pages.length || delta === 0) return layout;
  const pages = [...layout.pages];
  const [p] = pages.splice(page, 1);
  pages.splice(to, 0, p!);
  return { ...layout, pages };
}

export function updatePage(layout: SheetLayout, page: number, patch: Partial<LayoutPage>): SheetLayout {
  return withPage(layout, page, (p) => ({ ...p, ...patch }));
}

/** Move one block in the page's explicit reading order (created from the automatic order on first use). */
export function moveInOrder(layout: SheetLayout, page: number, ids: readonly string[], id: string, delta: number): SheetLayout {
  const i = ids.indexOf(id);
  const to = i + delta;
  if (i < 0 || to < 0 || to >= ids.length) return layout;
  const order = [...ids];
  order.splice(i, 1);
  order.splice(to, 0, id);
  return updatePage(layout, page, { order });
}

/** Kinds placed on any page. */
export function placedKinds(layout: SheetLayout): Set<string> {
  return new Set(layout.pages.flatMap((p) => p.blocks.map((b) => b.kind)));
}

/** Whether features blocks show every group: one that shows them all, or one for each. */
function showsEveryFeature(blocks: readonly LayoutBlock[]): boolean {
  const shown = blocks.map((b) => String(b.options?.groups ?? "all"));
  return shown.some((g) => !SINGLE_GROUPS.includes(g)) || SINGLE_GROUPS.every((g) => shown.includes(g));
}

/**
 * Whether a kind's content shows somewhere: a block of it, or a covering arrangement (skills nested in abilities, slots in
 * a spell table: any spell list but "by level", whose default is the full table).
 */
export function covered(layout: SheetLayout, kind: string): boolean {
  const blocks = layout.pages.flatMap((p) => p.blocks);
  const own = blocks.filter((b) => b.kind === kind);
  if (kind === "features") return showsEveryFeature(own);
  if (own.length > 0) return true;
  const abilities = blocks.filter((b) => b.kind === "abilities");
  const spellTable = blocks.some((b) => b.kind === "spells" && b.arrangement !== "by-level");
  return (kind === "skills" && abilities.some((b) => b.arrangement === "nested")) || (kind === "saves" && abilities.length > 0) || (kind === "slots" && spellTable);
}

/** Core kinds whose content is on no page (§11.3), in catalogue order. */
export function notOnSheet(layout: SheetLayout, cat: LayoutCatalogue | null): BlockKindInfo[] {
  return (cat?.kinds ?? []).filter((k) => k.core && !covered(layout, k.id));
}

/** A stable JSON form for "unsaved changes" checks. */
export function layoutKey(layout: SheetLayout | null): string {
  return layout ? JSON.stringify(layout) : "";
}
