import { A_TO_Z, type Column, type SortValue } from "./itemColumns";
import type { ItemListRow } from "./ItemGrid";

/** The catalogue's chosen sort: a column's key ("name" for the first one) and its direction (GitHub #143). */
export interface SortState { key: string; dir: "asc" | "desc" }

export const NAME_KEY = "name";
const LOW_TO_HIGH = ["low to high", "high to low"] as const;

/** A header click: up, then down, then back to the list's own order. */
export function nextSort(cur: SortState | null, key: string): SortState | null {
  if (cur?.key !== key) return { key, dir: "asc" };
  return cur.dir === "asc" ? { key, dir: "desc" } : null;
}

const compare = (a: string | number, b: string | number): number =>
  typeof a === "number" && typeof b === "number" ? a - b : String(a).localeCompare(String(b), undefined, { numeric: true, sensitivity: "base" });

/** The rows by the chosen column. A row without a value there comes last both ways, and equal rows keep their order. */
export function sortRows(rows: readonly ItemListRow[], columns: readonly Column[], sort: SortState | null): ItemListRow[] {
  if (!sort) return [...rows];
  const column = columns.find((c) => c.key === sort.key);
  if (!column && sort.key !== NAME_KEY) return [...rows];
  const valueOf = (r: ItemListRow): SortValue => (column ? column.sortBy(r.shown) : r.shown.name);
  const sign = sort.dir === "asc" ? 1 : -1;
  return rows.map((row) => ({ row, value: valueOf(row) }))
    .sort((a, b) => {
      if (a.value === null || b.value === null) return Number(a.value === null) - Number(b.value === null);
      return sign * compare(a.value, b.value);
    })
    .map((x) => x.row);
}

/** The sorts a phone lists, which shows no column headers: every column both ways, after the list's own order. */
export function sortOptions(columns: readonly Column[], ownOrder: string): { value: string; label: string }[] {
  const both = (key: string, label: string, [up, down]: readonly [string, string] = LOW_TO_HIGH) => [
    { value: `${key}:asc`, label: `${label}: ${up}` }, { value: `${key}:desc`, label: `${label}: ${down}` },
  ];
  return [{ value: "", label: ownOrder }, ...both(NAME_KEY, "Name", A_TO_Z), ...columns.flatMap((c) => both(c.key, c.label, c.ends))];
}

export const sortValue = (sort: SortState | null): string => (sort ? `${sort.key}:${sort.dir}` : "");
export function parseSort(value: string): SortState | null {
  const [key, dir] = value.split(":");
  return key && (dir === "asc" || dir === "desc") ? { key, dir } : null;
}
