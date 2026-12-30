import type { ReactNode } from "react";
import type { ItemSummary, Ruleset } from "../../api/contract";
import { RowDetail } from "../../components/RowDetail";
import { editionOf, NO_FILTER, visibleRows, groupVersions, type PreferredCopies, type ShownRow } from "../../lib/versions";
import { VersionButton } from "../builder/VersionMenu";
import { usePress } from "../play/rolls/usePress";
import { ARMOR_COLUMNS, WEAPON_COLUMNS, columnsFor, type Column, type ItemRow } from "./itemColumns";
import { NAME_KEY, nextSort, type SortState } from "./itemSort";

/** One add-item row (B-55 W3): one name, its shown version and the versions the filters keep. */
export type ItemListRow = ShownRow<ItemSummary>;

/** The item as a grid row: an other-edition version carries its edition, for the " (2014)" mark after its source. */
export function displayRow(i: ItemSummary, charEd: Ruleset): ItemRow {
  const ed = editionOf(i);
  return ed === "any" || ed === charEd ? i : { ...i, edition: ed };
}

/** Every item as a row, grouped by name and unfiltered (the base-item list). */
export const plainRows = (items: readonly ItemSummary[], charEd: Ruleset, preferred: PreferredCopies = {}): ItemListRow[] =>
  visibleRows(groupVersions(items), NO_FILTER, charEd, null, {}, preferred);

interface Props {
  rows: ItemListRow[];
  category: string;
  charEd: Ruleset;
  picked: string | null;
  onPick: (i: ItemSummary) => void;
  onAdd: (i: ItemSummary) => void;
  /** Opens the row's version menu under the count button. */
  onVersions?: (row: ItemListRow, anchor: HTMLElement) => void;
  /** Key of the row whose menu is open. */
  menuKey?: string | null;
  /** Shown instead of the rows when the list has items but the filters keep none. */
  emptyText?: ReactNode;
  label?: string;
  /** The columns, when they do not follow the category (a search over every category). */
  columns?: Column[];
  /** The chosen sort; with `onSort` the column headers are buttons that change it (GitHub #143). */
  sort?: SortState | null;
  onSort?: (s: SortState | null) => void;
  /** Opens the item's menu: a right-click anywhere on its row, a long press on its name or the menu key. */
  onMenu?: (i: ItemSummary, anchor: HTMLElement) => void;
}

const ARIA_SORT = { asc: "ascending", desc: "descending" } as const;

function HeaderCell({ id, label, className, sort, onSort }: { id: string; label: string; className?: string; sort: SortState | null; onSort?: (s: SortState | null) => void }) {
  if (!onSort) return <th scope="col" className={className}>{label}</th>;
  const dir = sort?.key === id ? sort.dir : null;
  return (
    <th scope="col" className={className} aria-sort={dir ? ARIA_SORT[dir] : "none"}>
      <button type="button" className={`eq-sort${dir ? ` ${dir}` : ""}`} onClick={() => onSort(nextSort(sort, id))}>{label}</button>
    </th>
  );
}

/** The row's name: a click picks the item; a long press (touch), right-click or the menu key opens its menu. */
function MenuName({ name, onPick, onMenu }: { name: string; onPick: () => void; onMenu: (anchor: HTMLElement) => void }) {
  const press = usePress(onPick, onMenu);
  return <button type="button" className="ap-name" {...press}>{name}</button>;
}

/**
 * Catalogue grid; the column set follows the category like the classic builder (armor, weapons, everything else). B-55 W3:
 * one row per name showing its shown version; a narrow version column (count + arrow) on every row once a row has versions.
 */
export function ItemGrid({ rows, category, charEd, picked, onPick, onAdd, onVersions, menuKey = null, emptyText, label = "Item catalog", columns, sort = null, onSort, onMenu }: Props) {
  const cols = columns ?? columnsFor(category);
  const versionColumn = rows.some((r) => r.versions.length > 1);
  const span = cols.length + 1 + (versionColumn ? 1 : 0);
  return (
    <div className="ap-scroll eq-scroll">
      <table className={`ap-grid eq-grid ${cols === ARMOR_COLUMNS || cols === WEAPON_COLUMNS ? "eq-ital" : ""} ${cols === ARMOR_COLUMNS ? "eq-armor" : ""}`} aria-label={label}>
        <thead>
          <tr>
            <HeaderCell id={NAME_KEY} label="Name" sort={sort} onSort={onSort} />
            {cols.map((c) => <HeaderCell key={c.key} id={c.key} label={c.label} className={`al-${c.align} k-${c.key}`} sort={sort} onSort={onSort} />)}
            {versionColumn && <th scope="col" className="eq-ver"><span className="sr-only">Versions</span></th>}
          </tr>
        </thead>
        <tbody>
          {rows.length === 0 && <tr className="ap-empty-row"><td colSpan={span}>{emptyText ?? "No items match."}</td></tr>}
          {rows.map((row) => {
            const i = row.shown;
            const r = displayRow(i, charEd);
            const sel = row.versions.some((v) => v.id === picked);
            return (
              <tr key={row.key} className={sel ? "sel" : ""} onMouseDown={() => onPick(i)} onDoubleClick={() => onAdd(i)}
                onContextMenu={onMenu && ((e) => { e.preventDefault(); onMenu(i, e.currentTarget.querySelector<HTMLElement>(".ap-name") ?? e.currentTarget); })}>
                <td className="eq-name">{onMenu ? <MenuName name={i.name} onPick={() => onPick(i)} onMenu={(a) => onMenu(i, a)} />
                  : <button type="button" className="ap-name" onClick={() => onPick(i)}>{i.name}</button>}<RowDetail parts={cols.map((c) => c.cell(r))} /></td>
                {cols.map((c) => <td key={c.key} className={`al-${c.align} k-${c.key}`}>{c.cell(r)}</td>)}
                {versionColumn && (
                  <td className="eq-ver" onMouseDown={(e) => e.stopPropagation()} onDoubleClick={(e) => e.stopPropagation()}>
                    {row.versions.length > 1 && onVersions && (
                      <VersionButton count={row.versions.length} rowName={row.name} open={menuKey === row.key} onOpen={(anchor) => onVersions(row, anchor)} />
                    )}
                  </td>
                )}
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
