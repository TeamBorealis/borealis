import type { InventoryItem } from "../../api/contract";

/** How the inventory can be sorted (GitHub #143). */
export type InventorySort = "name" | "equipped" | "type";

export const INVENTORY_SORTS: readonly { by: InventorySort; label: string }[] = [
  { by: "name", label: "Name" }, { by: "equipped", label: "Equipped First" }, { by: "type", label: "Type" },
];

const byName = (a: InventoryItem, b: InventoryItem): number => a.displayName.localeCompare(b.displayName, undefined, { numeric: true, sensitivity: "base" });

/** Equipped, then what can be equipped, then everything else. */
const equippedRank = (i: InventoryItem): number => (i.equipped ? 0 : i.equippable ? 1 : 2);

/** Weapons, armor and shields, other things to equip, then the rest. */
const typeRank = (i: InventoryItem): number => (i.isWeapon ? 0 : i.armor ? 1 : i.equippable ? 2 : 3);

const COMPARE: Record<InventorySort, (a: InventoryItem, b: InventoryItem) => number> = {
  name: byName,
  equipped: (a, b) => equippedRank(a) - equippedRank(b),
  type: (a, b) => typeRank(a) - typeRank(b) || a.category.localeCompare(b.category),
};

/** The ids of `items` in their sorted order. Lines that compare equal keep the order they had, so sorts build on each other. */
export function inventoryOrder(items: readonly InventoryItem[], by: InventorySort): string[] {
  return [...items].sort(COMPARE[by]).map((i) => i.id);
}
