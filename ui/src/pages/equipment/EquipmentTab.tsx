import { useMemo, useState } from "react";
import type { CharacterSnapshot, ItemCategory, ItemSummary } from "../../api/contract";
import { isApiError } from "../../api/contract";
import { Alert, Button, ComboBox, useConfirm } from "../../components";
import { editionsOf, effectiveFilter, groupVersions, sourcesOf, visibleRows, type PickerFilter, type VersionLike } from "../../lib/versions";
import { EditionSegments, SourceFilterButton } from "../builder/PickerFilterBar";
import { VersionMenu } from "../builder/VersionMenu";
import { usePhone } from "../../lib/phone";
import { useApi } from "../../state/ApiContext";
import { useCharacter } from "../../state/CharacterContext";
import { useEditionFilter } from "../../state/editionFilter";
import { usePreferredCopies } from "../../state/preferredCopies";
import { useAsync, useDebounced } from "../../state/useAsync";
import { Band, TwoPane } from "../spells/TwoPane";
import { CatalogMenu, type RunAdd } from "./CatalogMenu";
import { CoinsDialog } from "./CoinsDialog";
import { FacetFilterButton } from "./FacetFilterButton";
import { Glyph } from "./Glyph";
import { ItemGrid, plainRows, type ItemListRow } from "./ItemGrid";
import { InventoryPanel } from "./InventoryPanel";
import { QtyCommand } from "./QtyBox";
import { SEARCH_COLUMNS, columnsFor } from "./itemColumns";
import { activePicks, facetsOf, passesFacets, type FacetPicks } from "./itemFacets";
import { searchAllItems, searchEveryCategory } from "./itemSearch";
import { parseSort, sortOptions, sortRows, sortValue, type SortState } from "./itemSort";
import "./equipment.css";

/** Shown until the character's category list has loaded (the classic builder's first category). */
const FIRST_CATEGORY = "Adventuring Gear";
const COIN_LABELS = [["Copper:", "cp"], ["Silver:", "sp"], ["Electrum:", "ep"], ["Gold:", "gp"], ["Platinum:", "pp"]] as const;

/** What the category list depends on: edition, spellcasting classes and source restrictions. */
const categoryKey = (s: CharacterSnapshot | null) =>
  s ? JSON.stringify([s.ruleset, s.spellcasting.classes.map((c) => c.className), s.sourceRestrictions]) : "";

/** The Source checklist's key while the filter text searches every category (GitHub #83). */
const SEARCH_KEY = "\u0000search";

/** The character's item categories in the classic builder's order (`list_item_categories`). */
function useItemCategories(snapshot: CharacterSnapshot | null) {
  const api = useApi();
  const id = snapshot?.id ?? "";
  return useAsync(() => (id ? api.listItemCategories({ characterId: id }) : Promise.resolve([] as ItemCategory[])), [api, id, categoryKey(snapshot)]);
}

/**
 * What the Equipment sub-tab shows: "all" is the classic builder screen (catalogue, tools row, inventory); phones split it
 * into the "catalogue" and "inventory" sub-tabs (GitHub #33). One component serves both, so the catalogue keeps its
 * category, filters and picked item while the user flips to the inventory and back.
 */
export type GearView = "all" | "catalogue" | "inventory";

export function EquipmentTab({ view = "all" }: { view?: GearView }) {
  const api = useApi();
  const confirm = useConfirm();
  const { snapshot, mutate } = useCharacter();
  const [picked, setCategory] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [filterOn, setFilterOn] = useState(true);
  // B-55 W3: the Edition filter holds for the whole screen, the Source checklist per category (its sources differ).
  // TV1 (A4, C3): it starts on the character's edition and is the one the builder's pickers share.
  const { edition, initial: initialEdition, setEdition } = useEditionFilter();
  const [sourcesByCategory, setSourcesByCategory] = useState<Readonly<Record<string, readonly string[] | null>>>({});
  const [menuPicks, setMenuPicks] = useState<Readonly<Record<string, string>>>({});
  // GitHub #143: the filters per list, like its sources; one sort for the categories and one for a search's best matches
  const [facetsByList, setFacetsByList] = useState<Readonly<Record<string, FacetPicks>>>({});
  const [listSort, setListSort] = useState<SortState | null>(null);
  const [searchSort, setSearchSort] = useState<SortState | null>(null);
  const [itemMenu, setItemMenu] = useState<{ item: ItemSummary; anchor: HTMLElement; n: number } | null>(null);
  const [menu, setMenu] = useState<{ key: string; anchor: HTMLElement } | null>(null);
  const [pickedItem, setPickedItem] = useState<ItemSummary | null>(null);
  const [descId, setDescId] = useState<string | null>(null);
  const [addQty, setAddQty] = useState(1);
  const [buyQty, setBuyQty] = useState(1);
  const [coins, setCoins] = useState(false);
  const phone = usePhone();
  const q = useDebounced(filterOn ? query : "", 150);
  const cats = useItemCategories(snapshot);
  const listed = cats.data ?? [];
  // A category that is no longer listed (sources restricted, class changed) falls back to the first.
  const category = picked !== null && (!cats.data || listed.some((c) => c.name === picked)) ? picked : listed[0]?.name ?? FIRST_CATEGORY;
  const characterId = snapshot?.id;
  // GitHub #83: filter text searches every listed category; clearing it brings back the chosen category's list.
  // The typed text starts a search once it settles, and clearing it ends one at once.
  const searching = q.trim() !== "" && filterOn && query.trim() !== "";
  const names = listed.map((c) => c.name);
  const items = useAsync<{ items: ItemSummary[] }>(
    () => (searching ? searchEveryCategory(api, names, q, characterId) : searchAllItems(api, { category, characterId })),
    [api, searching ? names.join("\n") : category, q, characterId, categoryKey(snapshot)],
  );
  const rows = useMemo(() => groupVersions(items.data?.items ?? []), [items.data]);
  const charEd = snapshot?.ruleset ?? "dnd2024";
  const listKey = searching ? SEARCH_KEY : category;
  const filter: PickerFilter = { text: "", edition, sources: sourcesByCategory[listKey] ?? null };
  // A5: the Edition filter applies only to a category holding both editions. A 2024 character's Trade Goods are all 2014
  // items; filtering them to 2024 emptied the list while the category still counted them.
  const editions = useMemo(() => editionsOf(rows), [rows]);
  const { preferred } = usePreferredCopies();
  const facets = useMemo(() => facetsOf(items.data?.items ?? []), [items.data]);
  const picks = activePicks(facetsByList[listKey] ?? {}, facets);
  const kept = rows.map((r) => ({ ...r, all: r.all.filter((i) => passesFacets(i, picks)) })).filter((r) => r.all.length > 0);
  const columns = useMemo(() => (searching ? SEARCH_COLUMNS : columnsFor(category, items.data?.items)), [searching, category, items.data]);
  const [sort, setSort] = searching ? [searchSort, setSearchSort] : [listSort, setListSort];
  const visible = sortRows(visibleRows(kept, effectiveFilter(filter, editions), charEd, null, menuPicks, preferred), columns, sort);
  const listSources = useMemo(() => sourcesOf(rows), [rows]);
  const pickedId = pickedItem?.id ?? "";
  // A generic magic weapon or armor is added on a base picked in a second list, as in the classic builder.
  const bases = useAsync(() => (pickedId && characterId ? api.listBaseItems({ characterId, itemId: pickedId }) : Promise.resolve([] as ItemSummary[])), [api, pickedId, characterId]);
  const [base, setBase] = useState<ItemSummary | null>(null);
  if (!snapshot) return null;
  const inv = snapshot.inventory;
  const baseList = bases.data ?? [];
  const needsBase = baseList.length > 0;
  const chosenBase = needsBase && base && baseList.some((b) => b.id === base.id) ? base : null;
  const canAdd = !!pickedItem && !bases.loading && (!needsBase || !!chosenBase);

  // The status bar reports the result ("You have added N x 'X' to your inventory."), as in the classic builder.
  const add = async (item: ItemSummary, qty: number, buy: boolean, onBase?: string) => {
    const baseItemId = onBase ?? (item.id === pickedId && chosenBase ? chosenBase.id : undefined);
    await mutate(async (a, id) => {
      try {
        return await a.addItem({ characterId: id, itemId: item.id, quantity: qty, buy, baseItemId });
      } catch (e) {
        if (buy && isApiError(e) && e.code === "requirement_failed" && !(needsBase && !baseItemId)) {
          const r = await confirm({ title: "Not enough funds", body: "You cannot afford this. Add it without paying?", confirmLabel: "Add anyway" });
          if (r === "confirm") return a.addItem({ characterId: id, itemId: item.id, quantity: qty, buy: false, baseItemId });
        }
        throw e;
      }
    });
  };
  const runMenu: RunAdd = (item, qty, buy, baseItemId) => void add(item, qty, buy, baseItemId);
  const pick = (i: ItemSummary) => { setPickedItem(i); setDescId(i.id); if (i.id !== pickedId) setBase(null); };
  const setFilter = (f: PickerFilter) => { setEdition(f.edition); setSourcesByCategory((cur) => ({ ...cur, [listKey]: f.sources })); };
  // Choosing a category leaves a search over every category for that category's own list.
  const chooseCategory = (name: string) => { setCategory(name); setPickedItem(null); setQuery(""); };
  const setPicks = (p: FacetPicks) => setFacetsByList((cur) => ({ ...cur, [listKey]: p }));
  const clearFilters = () => { setFilter({ text: "", edition: initialEdition, sources: null }); setPicks({}); };
  const menuRow = menu ? visible.find((r) => r.key === menu.key) ?? null : null;
  // Sec. 1.2 rule 2: a menu pick becomes the row's shown version (and is selected, as a click on the row would).
  const pickVersion = (row: ItemListRow, v: VersionLike) => {
    menu?.anchor.focus();
    setMenu(null);
    setMenuPicks((cur) => ({ ...cur, [row.key]: v.id }));
    const item = row.versions.find((x) => x.id === v.id);
    if (item) pick(item);
  };
  const pickBase = (b: ItemSummary) => { setBase(b); setDescId(b.id); };
  const label = (c: ItemCategory) => `${c.name} (${c.count})`;
  // PH2 (GitHub #20): on phones Add and Buy stand just before the tools row, outside it, so they can stay pinned above the
  // bottom tabs while the item list is on screen (a sticky element sticks within its parent). Desktop keeps them in the row.
  const cmds = (
    <span className={phone ? "eq-cmds eq-pin" : "eq-cmds"}>
      <QtyCommand label="Add" value={addQty} onChange={setAddQty} disabled={!canAdd} onRun={() => pickedItem && canAdd && void add(pickedItem, addQty, false)} />
      <QtyCommand label="Buy" value={buyQty} onChange={setBuyQty} disabled={!canAdd} onRun={() => pickedItem && canAdd && void add(pickedItem, buyQty, true)} />
    </span>
  );
  const catalogue = view !== "inventory" && (
    <>
      <nav className="eq-cats" aria-label="Item categories">
        <Band title="Categories" />
        <div className="eq-cats-sub">Category</div>
        <ul>
          {listed.map((c) => <li key={c.name}><button type="button" aria-current={!searching && c.name === category} onClick={() => chooseCategory(c.name)}>{label(c)}</button></li>)}
        </ul>
      </nav>
      <div className="eq-items">
        <Band title={searching ? "All categories" : category} stats={COIN_LABELS.map(([n, k]) => [n, inv.coins[k]] as [string, number])} />
        <div className="eq-cats-narrow" style={{ padding: "6px 0" }}>
          <ComboBox aria-label="Category" value={category} onChange={chooseCategory} options={listed.map((c) => ({ value: c.name, label: label(c) }))} />
        </div>
        {cats.error && <Alert tone="danger">{cats.error}</Alert>}
        {items.error && <Alert tone="danger">{items.error}</Alert>}
        <ItemGrid rows={visible} category={category} columns={columns} sort={sort} onSort={setSort} charEd={charEd} picked={pickedItem?.id ?? null} onPick={pick} onAdd={(i) => void add(i, addQty, false)}
          onMenu={(item, anchor) => { pick(item); setItemMenu((cur) => ({ item, anchor, n: (cur?.n ?? 0) + 1 })); }}
          menuKey={menu?.key ?? null} onVersions={(row, anchor) => setMenu(menu?.key === row.key ? null : { key: row.key, anchor })}
          emptyText={rows.length > 0 ? <>Nothing matches these filters. <button type="button" className="pick-fclear" onClick={clearFilters}>Clear</button></> : searching ? "No item in any category matches." : undefined} />
        {itemMenu && <CatalogMenu key={itemMenu.n} item={itemMenu.item} anchor={itemMenu.anchor} baseId={itemMenu.item.id === pickedId ? chosenBase?.id ?? null : null} onRun={runMenu} />}
        {menu && menuRow && (
          <VersionMenu anchor={menu.anchor} rowName={menuRow.name} versions={menuRow.versions} charEd={charEd} shownId={menuRow.shown.id} chosenId={null}
            onPick={(v) => pickVersion(menuRow, v)} onClose={(restore) => { setMenu(null); if (restore) menu.anchor.focus(); }} />
        )}
        {bases.error && <Alert tone="danger">{bases.error}</Alert>}
        {needsBase && pickedItem && (
          <div className="eq-bases">
            <Band title={`Base item for ${pickedItem.name}`} />
            <ItemGrid label="Base items" rows={plainRows(baseList, charEd, preferred)} category={baseList[0]!.category} charEd={charEd} picked={chosenBase?.id ?? null} onPick={pickBase} onAdd={(b) => { setBase(b); }} />
          </div>
        )}
      </div>
      {phone && cmds}
      <div className="eq-tools">
        {!phone && cmds}
        <button type="button" className="eq-filter-tile" aria-label="Filter items" aria-pressed={filterOn} title="Turn the name filter on or off" onClick={() => setFilterOn((v) => !v)}><Glyph name="filter" /></button>
        <span className="eq-filter"><input type="text" aria-label="Filter text" placeholder="filter name and keywords..." value={query} onChange={(e) => setQuery(e.target.value)} /><button type="button" aria-label="Clear" onClick={() => setQuery("")}><Glyph name="x" /></button></span>
        {editions.length > 1 && <span className="eq-edition"><EditionSegments value={edition} onChange={setEdition} /></span>}
        <FacetFilterButton facets={facets} picks={picks} onChange={setPicks} />
        {phone && <span className="eq-sortlist"><ComboBox aria-label="Sort the list" value={sortValue(sort)} onChange={(v) => setSort(parseSort(v))} options={sortOptions(columns, searching ? "Best match" : "Default order")} /></span>}
        <span className="eq-source"><SourceFilterButton filter={filter} onChange={setFilter} sources={listSources} /></span>
        <Button className="eq-coins" onClick={() => setCoins(true)}>Manage coins: {inv.totalGp} gp</Button>
      </div>
    </>
  );
  const left = (
    <div className="eq-layout">
      {catalogue}
      {view !== "catalogue" && <InventoryPanel onSelectElement={setDescId} />}
      {coins && <CoinsDialog onClose={() => setCoins(false)} />}
    </div>
  );
  return <TwoPane left={left} descEmpty={!descId} descId={descId} />;
}
