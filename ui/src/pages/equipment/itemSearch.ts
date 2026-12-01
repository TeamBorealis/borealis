import type { Api, ItemSummary, Page } from "../../api/contract";

/** Rows asked for per `search_items` call (the backend's largest page). */
export const ITEM_PAGE = 1000;

/** A catalogue row of a search over every category: the category it is listed under (GitHub #83). */
export type FoundItem = ItemSummary & { listCategory: string };

/** Every row of an item search, page by page: a big category (every "Additional Spell") is never cut off. */
export async function searchAllItems(api: Api, args: Parameters<Api["searchItems"]>[0]): Promise<Page<ItemSummary>> {
  const items: ItemSummary[] = [];
  for (;;) {
    const page = await api.searchItems({ ...args, limit: ITEM_PAGE, offset: items.length });
    items.push(...page.items);
    if (page.items.length === 0 || items.length >= page.total) return { total: page.total, items };
  }
}

/** How well a name matches the typed text: exact, then prefix, then word prefix, then anywhere else (name or keywords). */
export function nameRank(name: string, query: string): number {
  const n = name.toLowerCase();
  const q = query.trim().toLowerCase();
  if (n === q) return 0;
  if (n.startsWith(q)) return 1;
  if (n.split(/[\s,(/-]+/).some((w) => w.startsWith(q))) return 2;
  return 3;
}

/**
 * GitHub #83: the filter text over every category the character sees. Each category is searched as its own list is (the
 * classic builder's word and keyword filter, its generated items, the character's sources), so a hit is exactly a row
 * that category would show, and it carries that category's name. Best name matches first, then by name, then in the
 * category list's order.
 */
export async function searchEveryCategory(
  api: Api, categories: readonly string[], query: string, characterId: string | undefined,
): Promise<Page<FoundItem>> {
  const found = await Promise.all(categories.map(async (category, order) => {
    const page = await searchAllItems(api, { category, query, characterId });
    return page.items.map((item) => ({ item: { ...item, listCategory: category }, order }));
  }));
  const items = found.flat()
    .map((f) => ({ ...f, rank: nameRank(f.item.name, query) }))
    .sort((a, b) => a.rank - b.rank || a.item.name.localeCompare(b.item.name) || a.order - b.order)
    .map((f) => f.item);
  return { total: items.length, items };
}
