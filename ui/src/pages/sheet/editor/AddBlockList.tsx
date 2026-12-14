/**
 * Add block (§11 redesign; §15): a search field (combobox) driving a listbox with group labels. Arrows, Home and End move,
 * Enter or a click adds the highlighted block at the first free space of the current page (its ghost shows there), and
 * dragging an item places it anywhere. Single-use blocks already on the sheet are aria-disabled, "on the sheet"; choosing
 * one selects it on its page.
 */
import { type KeyboardEvent, type PointerEvent, useEffect, useId, useMemo, useRef, useState } from "react";
import type { LayoutCatalogue, SheetLayout, UnplacedBlockInfo } from "../../../api/contract";
import { addGroups, flatOptions, type AddOption } from "./addBlockModel";
import { SearchIcon } from "./icons";

export interface AddBlockListProps {
  cat: LayoutCatalogue | null;
  layout: SheetLayout | null;
  unplaced: readonly UnplacedBlockInfo[];
  name(kind: string): string;
  /** The highlighted kind that can be added (its ghost shows on the page), or null. */
  onHighlight(kind: string | null): void;
  onAdd(kind: string): void;
  onReveal(kind: string): void;
  onPlaceUnplaced(index: number): void;
  onDragStart(e: PointerEvent<HTMLElement>, kind: string): void;
  /** Close; `back` puts the focus back on the Add block button. */
  onClose(back: boolean): void;
}

const MOVE: Record<string, (at: number, n: number) => number> = {
  ArrowDown: (at, n) => Math.min(n - 1, at + 1),
  ArrowUp: (at) => Math.max(0, at - 1),
  Home: () => 0,
  End: (_, n) => n - 1,
};

export function AddBlockList(p: AddBlockListProps) {
  const id = useId();
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const root = useRef<HTMLDivElement>(null);
  const groups = useMemo(() => addGroups(p.cat, p.layout, p.unplaced, p.name, query), [p.cat, p.layout, p.unplaced, p.name, query]);
  const options = flatOptions(groups);
  const current = options[Math.min(active, options.length - 1)] ?? null;
  const optId = (o: AddOption) => `${id}-${o.id}`;

  const highlight = current?.type === "kind" && !current.onSheet ? current.kind : null;
  const onHighlight = p.onHighlight;
  useEffect(() => { onHighlight(highlight); }, [highlight, onHighlight]);
  useEffect(() => () => onHighlight(null), [onHighlight]);
  const close = useRef(p.onClose);
  close.current = p.onClose;
  useEffect(() => {
    // A press outside closes the list; the Add block button toggles it itself.
    const away = (e: MouseEvent) => { if (!root.current?.contains(e.target as Node) && !(e.target as Element).closest?.("[data-add-block]")) close.current(false); };
    document.addEventListener("mousedown", away);
    return () => document.removeEventListener("mousedown", away);
  }, []);
  useEffect(() => {
    if (!current) return;
    const el = document.getElementById(optId(current));
    el?.scrollIntoView?.({ block: "nearest" });
  });

  const choose = (o: AddOption) => {
    p.onClose(o.type === "unplaced");
    if (o.type === "unplaced") p.onPlaceUnplaced(o.index);
    else if (o.onSheet) p.onReveal(o.kind);
    else p.onAdd(o.kind);
  };

  const onKey = (e: KeyboardEvent<HTMLInputElement>) => {
    const move = MOVE[e.key];
    if (move && options.length) { e.preventDefault(); setActive(move(active, options.length)); }
    else if (e.key === "Enter" && current) { e.preventDefault(); choose(current); }
    else if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); p.onClose(true); }
    else if (e.key === "Tab") p.onClose(false);
  };

  return (
    <div ref={root} id="le-add-list" className="le-add" role="dialog" aria-label="Add block">
      <div className="le-srch">
        <SearchIcon />
        <input type="text" role="combobox" aria-label="Search blocks" placeholder="Search blocks" autoFocus value={query}
          aria-expanded="true" aria-controls={`${id}-lb`} aria-autocomplete="list" aria-activedescendant={current ? optId(current) : undefined}
          onChange={(e) => { setQuery(e.target.value); setActive(0); }} onKeyDown={onKey} />
      </div>
      <div className="le-lb" id={`${id}-lb`} role="listbox" aria-label="Blocks">
        {groups.map((g) => (
          <div key={g.id} role="group" aria-labelledby={`${id}-g-${g.id}`}>
            <div className="le-gh" id={`${id}-g-${g.id}`} role="presentation">{g.title}</div>
            {g.options.map((o) => {
              const placed = o.type === "kind" && o.onSheet;
              return (
                <div key={o.id} id={optId(o)} role="option" aria-selected={o === current} aria-disabled={placed || undefined} aria-label={placed ? `${o.name}, on the sheet` : undefined}
                  className={`le-opt${o === current ? " act" : ""}${placed ? " dim" : ""}`} data-kind={o.kind}
                  onPointerDown={(e) => { if (o.type === "kind" && !o.onSheet) p.onDragStart(e, o.kind); }}
                  onPointerEnter={() => setActive(options.indexOf(o))}
                  onClick={() => { if (o.type !== "kind" || o.onSheet) choose(o); }}>
                  {o.name}{placed && <span className="le-mk" aria-hidden="true">on the sheet</span>}
                </div>
              );
            })}
          </div>
        ))}
        {!options.length && <p className="le-none">No block is called that.</p>}
      </div>
    </div>
  );
}
