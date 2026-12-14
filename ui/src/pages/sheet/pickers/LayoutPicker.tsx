import { type KeyboardEvent, type ReactNode, useEffect, useId, useRef, useState } from "react";
import "./pickers.css";
import type { LayoutList, LayoutSummary } from "../../../api/types/sheetLayout";
import { LayoutThumb } from "./LayoutThumb";

export interface LayoutPickerProps {
  list: LayoutList;
  /** The selected layout id. */
  value: string;
  onChange(id: string): void;
  /** Unsaved changes in the editor: a small dot after the name. */
  dirty?: boolean;
  label?: string;
  /** A control right after the picker button (the editor's ⋯ menu). */
  extra?: ReactNode;
}

/** Built-ins first, then the user's layouts (§10). */
export function layoutSections(list: LayoutList): { title: string; layouts: LayoutSummary[] }[] {
  const builtin = list.layouts.filter((l) => l.builtin);
  const mine = list.layouts.filter((l) => !l.builtin);
  return [{ title: "Built-in", layouts: builtin }, ...(mine.length ? [{ title: "My layouts", layouts: mine }] : [])];
}

/** Layout picker with thumbnails (§10): a list box of every layout, the one in use marked. */
export function LayoutPicker({ list, value, onChange, dirty, label = "Layout", extra }: LayoutPickerProps) {
  const [open, setOpen] = useState(false);
  const id = useId();
  const button = useRef<HTMLButtonElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const current = list.layouts.find((l) => l.id === value);

  useEffect(() => {
    if (!open) return;
    const sel = box.current?.querySelector<HTMLElement>("[aria-selected=true]") ?? box.current?.querySelector<HTMLElement>("[role=option]");
    sel?.focus();
    const away = (e: MouseEvent) => { if (!(e.target as Element).closest?.(".sl-layout")) setOpen(false); };
    document.addEventListener("mousedown", away);
    return () => document.removeEventListener("mousedown", away);
  }, [open]);

  const close = () => { setOpen(false); button.current?.focus(); };
  const pick = (v: string) => { close(); if (v !== value) onChange(v); };
  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    const items = [...(box.current?.querySelectorAll<HTMLElement>("[role=option]") ?? [])];
    const at = items.indexOf(document.activeElement as HTMLElement);
    const move = (to: number) => { e.preventDefault(); items[(to + items.length) % items.length]?.focus(); };
    if (e.key === "Escape") { e.preventDefault(); close(); }
    else if (e.key === "ArrowDown") move(at + 1);
    else if (e.key === "ArrowUp") move(at - 1);
    else if (e.key === "Home") move(0);
    else if (e.key === "End") move(items.length - 1);
    else if (e.key === "Tab") setOpen(false);
  };
  return (
    <div className="sl-layout">
      <span className="sl-label" id={`${id}-l`}>{label}</span>
      <span className="sl-pickwrap">
      {/* No aria-haspopup (WB-26): with it iOS WebKit drops the button trait. aria-expanded and aria-controls tell the state. */}
      <button ref={button} type="button" className="sl-pick-btn" aria-expanded={open} aria-controls={open ? `${id}-pop` : undefined} aria-labelledby={`${id}-l ${id}-v`}
        onClick={() => setOpen((o) => !o)} onKeyDown={(e) => { if (e.key === "ArrowDown") { e.preventDefault(); setOpen(true); } }}>
        {current && <LayoutThumb pages={current.thumbnail} width={14} />}
        <span id={`${id}-v`} className="sl-pick-text">{current?.name ?? value}{dirty && <span className="sr-only"> (unsaved changes)</span>}</span>
        {dirty && <span className="sl-dirty" title="Unsaved changes" aria-hidden="true">●</span>}
        <span className="sl-caret" aria-hidden="true">▾</span>
      </button>
      {extra}
      </span>
      {open && (
        <div ref={box} id={`${id}-pop`} className="sl-pop sl-layout-pop" role="listbox" aria-label={label} onKeyDown={onKey}>
          {layoutSections(list).map((s) => (
            <div key={s.title} role="group" aria-label={s.title}>
              <div className="sl-pop-sec" aria-hidden="true">{s.title}</div>
              {s.layouts.map((l) => (
                <div key={l.id} role="option" tabIndex={l.id === value ? 0 : -1} aria-selected={l.id === value} className="sl-pop-item"
                  onClick={() => pick(l.id)} onKeyDown={(e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); pick(l.id); } }}>
                  <LayoutThumb pages={l.thumbnail} width={34} />
                  <span className="sl-pop-text">
                    <b>{l.name}{l.id === list.effectiveId ? <span className="sl-badge">In use</span> : null}</b>
                    <small>{l.description || `${l.thumbnail.length} designed ${l.thumbnail.length === 1 ? "page" : "pages"}`}</small>
                  </span>
                </div>
              ))}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
