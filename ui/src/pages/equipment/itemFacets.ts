import type { ItemSummary } from "../../api/contract";

/** The catalogue's own filters, beside Edition and Source (GitHub #143). */
export type FacetId = "armor" | "weapon" | "rarity" | "attunement";
/** The ticked values of each filter; none ticked keeps everything. */
export type FacetPicks = Readonly<Partial<Record<FacetId, readonly string[]>>>;
/** A filter the list can use, with the values its items have. */
export interface Facet { id: FacetId; title: string; values: string[] }

const VARIES = "Varies";
/** Rarities from the most common to the rarest; one that varies stands after them. */
export const RARITIES = ["Common", "Uncommon", "Rare", "Very rare", "Legendary", "Artifact", VARIES] as const;
export const ARMOR_GROUPS = ["Light", "Medium", "Heavy", "Shield"] as const;
const WEAPON_GROUPS = ["Simple Melee", "Simple Ranged", "Martial Melee", "Martial Ranged"] as const;
const ATTUNEMENT = ["Requires attunement", "No attunement"] as const;
const RARITY_WORDS = /very rare|uncommon|common|rare|legendary|artifact/gi;

/**
 * The rarity in one of the known names, whatever way its content writes it: "Very Rare" is "Very rare", and an item with
 * several ("Uncommon (+1), Rare (+2)") varies. A name this list doesn't know stays as it is; ordinary gear has none.
 */
export function rarityName(raw: string | undefined): string | null {
  const text = raw?.trim() ?? "";
  if (!text) return null;
  const named = [...new Set((text.match(RARITY_WORDS) ?? []).map((w) => w.toLowerCase()))];
  if (named.length > 1 || /\bvar(?:ies|ious|iable)\b/i.test(text)) return VARIES;
  return named.length === 1 ? named[0]!.charAt(0).toUpperCase() + named[0]!.slice(1) : text;
}

export const weaponGroup = (i: { weapon?: ItemSummary["weapon"] | null }): string => (i.weapon ? `${i.weapon.proficiency} ${i.weapon.kind}`.trim() : "");

const FACETS: readonly { id: FacetId; title: string; order: readonly string[]; value: (i: ItemSummary) => string | null }[] = [
  { id: "armor", title: "Armor type", order: ARMOR_GROUPS, value: (i) => i.armor?.group || null },
  { id: "weapon", title: "Weapon group", order: WEAPON_GROUPS, value: (i) => weaponGroup(i) || null },
  { id: "rarity", title: "Rarity", order: RARITIES, value: (i) => rarityName(i.rarity) },
  { id: "attunement", title: "Attunement", order: ATTUNEMENT, value: (i) => ATTUNEMENT[i.requiresAttunement ? 0 : 1] },
];

/** `value`'s place in `order`; a value the order doesn't know comes last. */
export const rankIn = (order: readonly string[], value: string): number => {
  const at = order.indexOf(value);
  return at < 0 ? order.length : at;
};

/** The filters worth offering for these items: those with more than one value among them. */
export function facetsOf(items: readonly ItemSummary[]): Facet[] {
  return FACETS.flatMap(({ id, title, order, value }) => {
    const values = [...new Set(items.map(value).filter((v): v is string => v !== null))];
    if (values.length < 2) return [];
    return [{ id, title, values: values.sort((a, b) => rankIn(order, a) - rankIn(order, b) || a.localeCompare(b)) }];
  });
}

/** The picks that count for a list offering `facets`: a value the list no longer has never hides everything. */
export function activePicks(picks: FacetPicks, facets: readonly Facet[]): FacetPicks {
  return Object.fromEntries(facets.map((f) => [f.id, (picks[f.id] ?? []).filter((v) => f.values.includes(v))]));
}

export const pickCount = (picks: FacetPicks): number => Object.values(picks).reduce((n, v) => n + v.length, 0);

/** An item passes when every filter in use has its value ticked. */
export function passesFacets(item: ItemSummary, picks: FacetPicks): boolean {
  return FACETS.every(({ id, value }) => {
    const kept = picks[id] ?? [];
    if (kept.length === 0) return true;
    const v = value(item);
    return v !== null && kept.includes(v);
  });
}
