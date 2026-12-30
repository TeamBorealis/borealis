import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { InventoryItem, ItemSummary } from "../api/contract";
import { installNativeMenuGuard } from "../lib/nativeMenu";
import { inventoryOrder } from "../pages/equipment/inventorySort";
import { ARMOR_COLUMNS, WEAPON_COLUMNS, columnsFor } from "../pages/equipment/itemColumns";
import { facetsOf, passesFacets, rarityName } from "../pages/equipment/itemFacets";
import { nextSort, sortRows, type SortState } from "../pages/equipment/itemSort";
import type { ItemListRow } from "../pages/equipment/ItemGrid";

// GitHub #143 (suggested by Tjop Vaoxad): sorting and filtering the equipment lists.

const item = (name: string, over: Partial<ItemSummary> = {}): ItemSummary => ({
  id: name, name, type: "Item", source: "S", sourceName: "S", shortDescription: "", rulesets: [], category: "Gear",
  costCp: 0, weight: 0, requiresAttunement: false, ...over,
} as ItemSummary);
const armor = (name: string, group: string, acBase: number) => item(name, {
  category: "Armor", armor: { group, acText: `${acBase}`, acBase, addsDex: false, dexCap: null, strength: null, stealthDisadvantage: false },
});
const row = (i: ItemSummary): ItemListRow => ({ key: i.id, name: i.name, all: [i], versions: [i], shown: i, chosen: null });
const sorted = (items: ItemSummary[], cols: ReturnType<typeof columnsFor>, sort: SortState | null) => sortRows(items.map(row), cols, sort).map((r) => r.name);

describe("catalogue sorting", () => {
  const gear = [item("Rope", { costCp: 100, weight: 10 }), item("Gift"), item("Torch", { costCp: 1, weight: 1 }), item("Tent", { costCp: 200, weight: 2 })];
  const cols = columnsFor("Gear", gear);

  it("a header click sorts up, then down, then goes back to the list's own order", () => {
    const up = nextSort(null, "price");
    expect(up).toEqual({ key: "price", dir: "asc" });
    const down = nextSort(up, "price");
    expect(down).toEqual({ key: "price", dir: "desc" });
    expect(nextSort(down, "price")).toBeNull();
    expect(nextSort(down, "weight")).toEqual({ key: "weight", dir: "asc" });
  });

  it("prices and weights sort by number, and items without one come last both ways", () => {
    expect(sorted(gear, cols, { key: "price", dir: "asc" })).toEqual(["Torch", "Rope", "Tent", "Gift"]);
    expect(sorted(gear, cols, { key: "price", dir: "desc" })).toEqual(["Tent", "Rope", "Torch", "Gift"]);
    expect(sorted(gear, cols, { key: "weight", dir: "asc" })).toEqual(["Torch", "Tent", "Rope", "Gift"]);
  });

  it("no sort, or a column this list does not have, keeps the order", () => {
    expect(sorted(gear, cols, null)).toEqual(["Rope", "Gift", "Torch", "Tent"]);
    expect(sorted(gear, cols, { key: "ac", dir: "asc" })).toEqual(["Rope", "Gift", "Torch", "Tent"]);
  });

  it("equal values keep their order in both directions", () => {
    const same = [item("B", { costCp: 5 }), item("A", { costCp: 5 }), item("C", { costCp: 1 })];
    expect(sorted(same, cols, { key: "price", dir: "asc" })).toEqual(["C", "B", "A"]);
    expect(sorted(same, cols, { key: "price", dir: "desc" })).toEqual(["B", "A", "C"]);
  });

  it("names sort with their numbers in order", () => {
    const n = ["Arrows (20)", "arrows (3)", "Bow"].map((x) => item(x));
    expect(sorted(n, cols, { key: "name", dir: "asc" })).toEqual(["arrows (3)", "Arrows (20)", "Bow"]);
  });

  it("armor class sorts by its number and armor groups from light to shields", () => {
    const a = [armor("Shield", "Shield", 2), armor("Plate", "Heavy", 18), armor("Leather", "Light", 11), armor("Hide", "Medium", 12)];
    expect(sorted(a, ARMOR_COLUMNS, { key: "ac", dir: "desc" })).toEqual(["Plate", "Hide", "Leather", "Shield"]);
    expect(sorted(a, ARMOR_COLUMNS, { key: "group", dir: "asc" })).toEqual(["Leather", "Hide", "Plate", "Shield"]);
  });

  it("damage sorts by its average", () => {
    const w = (name: string, damage: string) => item(name, { weapon: { damage, damageType: "x", properties: [], mastery: null, proficiency: "Simple", kind: "Melee" } as unknown as ItemSummary["weapon"] });
    expect(sorted([w("Axe", "1d12"), w("Sword", "2d6"), w("Dagger", "1d4"), w("Dart", "1")], WEAPON_COLUMNS, { key: "damage", dir: "asc" }))
      .toEqual(["Dart", "Dagger", "Axe", "Sword"]);
  });

  it("magic items get a Rarity column, sorted from common to artifact", () => {
    const m = [item("Crown", { rarity: "Artifact" }), item("Ring", { rarity: "Very Rare" }), item("Cloak", { rarity: "Uncommon" }), item("Mystery", { rarity: "Rarity Varies" }), item("Potion", { rarity: "Common" })];
    const c = columnsFor("Wondrous Items", m);
    expect(c.map((x) => x.label)).toEqual(["Price", "Weight", "Rarity", "Source"]);
    expect(sorted(m, c, { key: "rarity", dir: "asc" })).toEqual(["Potion", "Cloak", "Ring", "Crown", "Mystery"]);
    expect(columnsFor("Gear", gear).map((x) => x.label)).toEqual(["Price", "Weight", "Source"]);
  });
});

describe("catalogue filters", () => {
  it("rarity texts of any writing become one of the known names", () => {
    expect(["rare", "Very Rare", "Uncommon (+1), Rare (+2), or Very Rare (+3)", "Rarity Varies", "Unknown (magic)", " legendary "].map(rarityName))
      .toEqual(["Rare", "Very rare", "Varies", "Varies", "Unknown (magic)", "Legendary"]);
    expect(rarityName(undefined)).toBeNull();
  });

  it("a filter is offered only when the list holds more than one of its values, in their natural order", () => {
    const list = [armor("Plate", "Heavy", 18), armor("Leather", "Light", 11), item("Ring", { rarity: "Rare", requiresAttunement: true }), item("Potion", { rarity: "Rare" })];
    expect(facetsOf(list)).toEqual([
      { id: "armor", title: "Armor type", values: ["Light", "Heavy"] },
      { id: "attunement", title: "Attunement", values: ["Requires attunement", "No attunement"] },
    ]);
    expect(facetsOf([armor("Plate", "Heavy", 18)])).toEqual([]);
  });

  it("an item passes when it has one of the ticked values of every filter in use", () => {
    const ring = item("Ring", { rarity: "Rare", requiresAttunement: true });
    expect(passesFacets(ring, {})).toBe(true);
    expect(passesFacets(ring, { rarity: [] })).toBe(true);
    expect(passesFacets(ring, { rarity: ["Common", "Rare"] })).toBe(true);
    expect(passesFacets(ring, { rarity: ["Rare"], attunement: ["No attunement"] })).toBe(false);
    expect(passesFacets(ring, { armor: ["Light"] })).toBe(false);
  });
});

describe("inventory sorting", () => {
  const line = (id: string, over: Partial<InventoryItem> = {}) => ({ id, displayName: id, category: "Adventuring Gear", equipped: null, equippable: false, isWeapon: false, armor: null, ...over }) as InventoryItem;
  const items = [
    line("Torch"), line("Sword", { isWeapon: true, equippable: true, category: "Weapons" }), line("Rope"),
    line("Shield", { armor: {} as InventoryItem["armor"], equippable: true, equipped: "secondary", category: "Armor" }),
    line("Ring", { equippable: true, category: "Rings" }), line("Axe", { isWeapon: true, equippable: true, equipped: "primary", category: "Weapons" }),
  ];

  it("by name", () => expect(inventoryOrder(items, "name")).toEqual(["Axe", "Ring", "Rope", "Shield", "Sword", "Torch"]));
  it("equipped first, then what can be equipped, then the rest, each in the order it had", () =>
    expect(inventoryOrder(items, "equipped")).toEqual(["Shield", "Axe", "Sword", "Ring", "Torch", "Rope"]));
  it("by type: weapons, armor, other equipment, then the rest by category", () =>
    expect(inventoryOrder([...items, line("Lute", { category: "Musical Instruments" })], "type")).toEqual(["Sword", "Axe", "Shield", "Ring", "Torch", "Rope", "Lute"]));
});

describe("the web view's own right-click menu", () => {
  let off: () => void;
  beforeEach(() => {
    off = installNativeMenuGuard(document);
    document.body.innerHTML = '<p id="p">Some text</p><button id="b">Go</button><input id="i"><input id="c" type="checkbox"><textarea id="t"></textarea><div id="e" contenteditable="true"><b id="eb">x</b></div>';
  });
  afterEach(() => { off(); document.body.innerHTML = ""; document.getSelection()?.removeAllRanges(); });
  const el = (id: string) => document.getElementById(id)!;
  /** Right-clicks and says whether the web view's menu would open. */
  const opens = (id: string) => {
    el(id).dispatchEvent(new MouseEvent("mousedown", { bubbles: true, button: 2 }));
    return el(id).dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true }));
  };

  it("stays closed on the app's own parts", () => expect(["p", "b", "c"].map(opens)).toEqual([false, false, false]));
  it("opens in text fields and editors, for paste", () => expect(["i", "t", "e", "eb"].map(opens)).toEqual([true, true, true, true]));
  it("opens on selected text, for copy, and only there", () => {
    document.getSelection()!.selectAllChildren(el("p"));
    expect(opens("p")).toBe(true);
    expect(opens("b")).toBe(false);
  });
  it("a word the right-click itself selects does not count (macOS)", () => {
    el("p").dispatchEvent(new MouseEvent("mousedown", { bubbles: true, button: 2 }));
    document.getSelection()!.selectAllChildren(el("p"));
    expect(el("p").dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true }))).toBe(false);
    expect(document.getSelection()!.isCollapsed).toBe(true);
  });
});
