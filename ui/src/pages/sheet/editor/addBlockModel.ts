/**
 * The Add block list (§11 redesign, replacing the palette): "From the imported file" (blocks an import could not place)
 * and "Not on the sheet" (core kinds with content and no block) at the top, only when there are any, then every kind in
 * its catalogue group, by name only. Any block can be added again (GitHub #142); one that shows a fixed set of values says
 * when it is already on the sheet.
 */
import type { BlockGroupId, BlockKindInfo, LayoutCatalogue, SheetLayout, UnplacedBlockInfo } from "../../../api/contract";
import { covered, placedKinds } from "./layoutOps";
import { variantName, variantsOf } from "./palette";

export const GROUP_NAMES: Record<BlockGroupId, string> = {
  core: "Core",
  combat: "Combat & features",
  spells: "Spells",
  gear: "Gear",
  story: "Story",
};

export type AddOption =
  | { type: "kind"; id: string; kind: string; name: string; onSheet: boolean }
  | { type: "unplaced"; id: string; index: number; kind: string; name: string };

export interface AddGroup {
  id: string;
  title: string;
  options: AddOption[];
}

/** A kind's mark (§11.3): "placed" for a kind on the sheet whose copies show the same again, "missing" for core content with no block. */
export function kindMark(layout: SheetLayout | null, kind: BlockKindInfo): "placed" | "missing" | null {
  if (!layout) return null;
  if (!kind.repeat && placedKinds(layout).has(kind.id)) return "placed";
  if (kind.core && !covered(layout, kind.id)) return "missing";
  return null;
}

const matches = (name: string, query: string): boolean => name.toLowerCase().includes(query.trim().toLowerCase());

/** The groups of the list for a search query ("" shows everything); empty groups are left out. */
export function addGroups(
  cat: LayoutCatalogue | null,
  layout: SheetLayout | null,
  unplaced: readonly UnplacedBlockInfo[],
  name: (kind: string) => string,
  query = "",
): AddGroup[] {
  const kinds = cat?.kinds ?? [];
  const kindOption = (k: BlockKindInfo): AddOption => ({ type: "kind", id: `k-${k.id}`, kind: k.id, name: k.name, onSheet: kindMark(layout, k) === "placed" });
  const missing = kinds.filter((k) => kindMark(layout, k) === "missing");
  const groups: AddGroup[] = [
    {
      id: "imported",
      title: "From the imported file",
      options: unplaced.map((u, i) => ({ type: "unplaced", id: `u-${i}`, index: i, kind: u.block.kind, name: `${name(u.block.kind)} (page ${u.page + 1})` })),
    },
    { id: "missing", title: "Not on the sheet", options: missing.map(kindOption) },
  ];
  const variants = (k: BlockKindInfo): AddOption[] => variantsOf(k.id).map((id) => ({ type: "kind", id: `k-${id}`, kind: id, name: variantName(id) ?? k.name, onSheet: false }));
  for (const k of kinds) {
    const options = [...(missing.includes(k) ? [] : [kindOption(k)]), ...variants(k)];
    if (!options.length) continue;
    const g = groups.find((x) => x.id === k.group);
    if (g) g.options.push(...options);
    else groups.push({ id: k.group, title: GROUP_NAMES[k.group] ?? k.group, options });
  }
  return groups
    .map((g) => ({ ...g, options: g.options.filter((o) => matches(o.name, query)) }))
    .filter((g) => g.options.length > 0);
}

/** Every option of the groups, in list order (for arrow keys). */
export function flatOptions(groups: readonly AddGroup[]): AddOption[] {
  return groups.flatMap((g) => g.options);
}
