import type { ReactNode } from "react";
import type { ArmorFacts, Ruleset, WeaponFacts } from "../../api/contract";
import { editionMarks, EditionSuffix } from "../../components";
import { ARMOR_GROUPS, RARITIES, rankIn, rarityName, weaponGroup } from "./itemFacets";

export interface ItemRow {
  id: string;
  name: string;
  weight: number;
  costCp: number;
  category: string;
  sourceName?: string;
  armor?: ArmorFacts | null;
  weapon?: WeaponFacts | null;
  rarity?: string;
  /** B-55 W3: set only on a version written for the other edition than the character's. */
  edition?: Ruleset;
  /** GitHub #83: the category a search over every category found the item in. */
  listCategory?: string;
}

export type Align = "l" | "c" | "r";

/** What a column sorts by (GitHub #143); null = the item has nothing there. */
export type SortValue = string | number | null;

export const A_TO_Z = ["A to Z", "Z to A"] as const;

export interface Column {
  key: string;
  label: string;
  align: Align;
  cell: (r: ItemRow) => ReactNode;
  sortBy: (r: ItemRow) => SortValue;
  /** What its two directions are called in a list of sorts; from low to high when left out. */
  ends?: readonly [up: string, down: string];
}

const CP_PER_SP = 10;
const CP_PER_GP = 100;

/** Price in the largest whole coin (classic builder: "5 gp", "5 sp", "1 cp"). */
export function priceText(cp: number): string {
  if (!cp) return "";
  if (cp % CP_PER_GP === 0) return `${cp / CP_PER_GP} gp`;
  if (cp % CP_PER_SP === 0) return `${cp / CP_PER_SP} sp`;
  return `${cp} cp`;
}
export const weightText = (w: number): string => (w ? `${w} lb.` : "");
/** "14 + Dex (max 2)" reads "14 + Dex modifier (max 2)" in the Armor grid. */
export const armorClassText = (a: ArmorFacts): string => a.acText.replace(/\bDex\b(?! modifier)/, "Dex modifier");

/** The average of "2d6" (7) or a flat "1"; null for damage that is neither. */
function averageDamage(damage: string): number | null {
  const m = /^(?:(\d+)d)?(\d+)/.exec(damage.trim());
  if (!m) return null;
  return m[1] === undefined ? Number(m[2]) : (Number(m[1]) * (Number(m[2]) + 1)) / 2;
}
const orNull = (text: string | null | undefined): string | null => (text ? text : null);

const price = (align: Align): Column => ({ key: "price", label: "Price", align, cell: (r) => priceText(r.costCp), sortBy: (r) => r.costCp || null });
const weight = (align: Align): Column => ({ key: "weight", label: "Weight", align, cell: (r) => weightText(r.weight), sortBy: (r) => r.weight || null });
/** The source name, with " (2014)" / " (2024)" after it on other-edition rows (B-55 sec. 1.3). */
const sourceCell = (r: ItemRow): ReactNode =>
  r.sourceName ? <span className="eq-src">{r.sourceName}<EditionSuffix marks={editionMarks(r)} sourceName={r.sourceName} /></span> : "";
const source = (align: Align): Column => ({ key: "source", label: "Source", align, cell: sourceCell, sortBy: (r) => orNull(r.sourceName), ends: A_TO_Z });
/** GitHub #143: a magic item's rarity, sorted from common to artifact. */
const RARITY: Column = {
  key: "rarity", label: "Rarity", align: "c", cell: (r) => rarityName(r.rarity) ?? "",
  sortBy: (r) => { const name = rarityName(r.rarity); return name === null ? null : rankIn(RARITIES, name); },
  ends: ["common first", "rarest first"],
};

export const ARMOR_COLUMNS: Column[] = [
  price("c"), weight("c"),
  { key: "ac", label: "Armor class", align: "c", cell: (r) => (r.armor ? armorClassText(r.armor) : ""), sortBy: (r) => r.armor?.acBase ?? null },
  { key: "str", label: "Strength", align: "c", cell: (r) => r.armor?.strength ?? "", sortBy: (r) => r.armor?.strength ?? null },
  { key: "stealth", label: "Stealth", align: "c", cell: (r) => (r.armor?.stealthDisadvantage ? "Disadvantage" : ""), sortBy: (r) => (r.armor?.stealthDisadvantage ? "Disadvantage" : null), ends: A_TO_Z },
  { key: "group", label: "Group", align: "c", cell: (r) => r.armor?.group ?? "", sortBy: (r) => (r.armor?.group ? rankIn(ARMOR_GROUPS, r.armor.group) : null), ends: ["light to heavy", "heavy to light"] },
  source("l"),
];

export const WEAPON_COLUMNS: Column[] = [
  price("c"), weight("c"),
  { key: "damage", label: "Damage", align: "c", cell: (r) => (r.weapon ? `${r.weapon.damage} ${r.weapon.damageType}`.trim() : ""), sortBy: (r) => (r.weapon ? averageDamage(r.weapon.damage) : null) },
  { key: "props", label: "Properties", align: "l", cell: (r) => r.weapon?.properties.join(", ") ?? "", sortBy: (r) => orNull(r.weapon?.properties.join(", ")), ends: A_TO_Z },
  { key: "mastery", label: "Mastery", align: "c", cell: (r) => r.weapon?.mastery ?? "", sortBy: (r) => orNull(r.weapon?.mastery), ends: A_TO_Z },
  { key: "group", label: "Group", align: "c", cell: weaponGroup, sortBy: (r) => orNull(weaponGroup(r)), ends: A_TO_Z },
  source("l"),
];

/** Packs, gear, tools: NAME, PRICE, WEIGHT, SOURCE. */
export const DEFAULT_COLUMNS: Column[] = [price("r"), weight("l"), source("r")];

/** Magic items: the plain columns with their rarity. */
export const MAGIC_COLUMNS: Column[] = [price("r"), weight("l"), RARITY, source("r")];

/** A search over every category (GitHub #83): where each item is listed, then the plain columns. */
export const SEARCH_COLUMNS: Column[] = [
  { key: "category", label: "Category", align: "l", cell: (r) => r.listCategory ?? r.category, sortBy: (r) => r.listCategory ?? r.category, ends: A_TO_Z },
  ...DEFAULT_COLUMNS,
];

/** The columns of a category's list; a plain list whose items have a rarity shows it. */
export function columnsFor(category: string, items: readonly Pick<ItemRow, "rarity">[] = []): Column[] {
  if (/armor/i.test(category)) return ARMOR_COLUMNS;
  if (/weapons/i.test(category)) return WEAPON_COLUMNS;
  return items.some((i) => i.rarity) ? MAGIC_COLUMNS : DEFAULT_COLUMNS;
}
