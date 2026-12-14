import { type KeyboardEvent, useEffect, useId, useRef, useState } from "react";
import "./pickers.css";
import type { DesignInfo, DesignSummary } from "../../../api/types/sheetLayout";

export interface DesignPickerProps {
  designs: DesignSummary[];
  /** The stored choice: "auto", "borealis" or a design id. */
  value: string;
  info: DesignInfo | null;
  onChange(design: string): void;
  label?: string;
  /** A tooltip on the button (the editor shows why Auto chose the design there). */
  title?: string;
}

/** One row of the menu. `value` is what is stored ("borealis" for the general design). */
export interface DesignRow {
  value: string;
  title: string;
  sub: string;
  accent: string | null;
  /** Expansions sit under their class. */
  nested: boolean;
  /** Section heading shown above this row. */
  section: string | null;
}

/** The stored value of a design summary: the general design is stored as "borealis" (§14). */
export const designValue = (d: DesignSummary): string => (d.kind === "general" ? "borealis" : d.id);

/** The rows of the picker (§9.2): Auto (with what it chose and why), the general design, then every class design followed
 * by its expansions. */
export function designRows(designs: DesignSummary[], value: string, info: DesignInfo | null): DesignRow[] {
  const autoSub = value === "auto" && info ? `Now: ${info.design.label}. ${info.reason}` : "Follows the character's highest class";
  const rows: DesignRow[] = [{ value: "auto", title: "Auto (highest class)", sub: autoSub, accent: value === "auto" && info ? info.design.accent : null, nested: false, section: null }];
  const general = designs.find((d) => d.kind === "general");
  if (general) rows.push({ value: "borealis", title: general.name, sub: "For classes without a design (homebrew, imported)", accent: general.accent, nested: false, section: "General" });
  const classes = designs.filter((d) => d.kind === "class");
  classes.forEach((c, i) => {
    rows.push({ value: c.id, title: c.name, sub: "Class design", accent: c.accent, nested: false, section: i === 0 ? "Class designs" : null });
    for (const x of designs.filter((d) => d.kind === "expansion" && d.classId === c.id)) {
      rows.push({ value: x.id, title: `${x.name}`, sub: `${c.name} expansion: accent colour, sigil and ornament`, accent: x.accent, nested: true, section: null });
    }
  });
  return rows;
}

/** The rows split at their section headings: the rows before the first heading have no title. */
export function designSections(rows: DesignRow[]): { title: string | null; rows: DesignRow[] }[] {
  const out: { title: string | null; rows: DesignRow[] }[] = [];
  for (const r of rows) {
    const last = out[out.length - 1];
    if (r.section !== null || !last) out.push({ title: r.section, rows: [r] });
    else last.rows.push(r);
  }
  return out;
}

/** The label of the current choice on the button. */
export function designButtonLabel(designs: DesignSummary[], value: string, info: DesignInfo | null): string {
  if (value === "auto") return info ? `Auto · ${info.design.label}` : "Auto";
  if (value === "borealis") return "Borealis";
  const d = designs.find((x) => x.id === value);
  if (!d) return info?.design.label ?? value;
  if (d.kind !== "expansion") return d.name;
  const cls = designs.find((x) => x.id === d.classId);
  return cls ? `${cls.name} · ${d.name}` : d.name;
}

/** Design picker (§9.2, §15): a menu of radio items; arrows move, Enter picks, Escape closes. */
export function DesignPicker({ designs, value, info, onChange, label = "Design", title }: DesignPickerProps) {
  const [open, setOpen] = useState(false);
  const id = useId();
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  const rows = designRows(designs, value, info);
  const accent = info?.design.accent ?? designs.find((d) => designValue(d) === value)?.accent ?? null;

  useEffect(() => {
    if (!open) return;
    const items = menu.current?.querySelectorAll<HTMLElement>("[role=menuitemradio]");
    const current = menu.current?.querySelector<HTMLElement>("[aria-checked=true]");
    (current ?? items?.[0])?.focus();
    const away = (e: MouseEvent) => { if (!(e.target as Element).closest?.(".sl-design")) setOpen(false); };
    document.addEventListener("mousedown", away);
    return () => document.removeEventListener("mousedown", away);
  }, [open]);

  const close = () => { setOpen(false); button.current?.focus(); };
  const pick = (v: string) => { close(); if (v !== value) onChange(v); };
  const onMenuKey = (e: KeyboardEvent<HTMLDivElement>) => {
    const items = [...(menu.current?.querySelectorAll<HTMLElement>("[role=menuitemradio]") ?? [])];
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
    <div className="sl-design">
      <span className="sl-label" id={`${id}-l`}>{label}</span>
      {/* No aria-haspopup (WB-26): with it iOS WebKit drops the button trait. aria-expanded and aria-controls tell the state. */}
      <button ref={button} type="button" className="sl-pick-btn" aria-expanded={open} aria-controls={open ? `${id}-pop` : undefined} aria-labelledby={`${id}-l ${id}-v`}
        title={title} onClick={() => setOpen((o) => !o)} onKeyDown={(e) => { if (e.key === "ArrowDown") { e.preventDefault(); setOpen(true); } }}>
        <Swatch accent={accent} />
        <span id={`${id}-v`} className="sl-pick-text">{designButtonLabel(designs, value, info)}</span>
        <span className="sl-caret" aria-hidden="true">▾</span>
      </button>
      {open && (
        <div id={`${id}-pop`} className="sl-pop sl-design-pop">
          {/* The menu holds only its items and labelled groups (§15); the note sits outside it. */}
          <div ref={menu} role="menu" aria-label={label} onKeyDown={onMenuKey}>
            {designSections(rows).map((sec) => {
              const items = sec.rows.map((r) => (
                <button key={r.value} type="button" role="menuitemradio" aria-checked={r.value === value} tabIndex={r.value === value ? 0 : -1}
                  className={`sl-pop-item ${r.nested ? "nested" : ""}`} onClick={() => pick(r.value)}>
                  <Swatch accent={r.accent} />
                  <span className="sl-pop-text"><b>{r.title}</b><small>{r.sub}</small></span>
                </button>
              ));
              if (!sec.title) return items;
              return (
                <div key={sec.title} role="group" aria-label={sec.title}>
                  <div className="sl-pop-sec" aria-hidden="true">{sec.title}</div>
                  {items}
                </div>
              );
            })}
          </div>
          <p className="sl-pop-foot">The design and the art amount belong to this character. Characters made before 1.6 keep the general Borealis design until you change it.</p>
        </div>
      )}
    </div>
  );
}

/** The design's accent as a small square (never the only cue: the name is always next to it). */
export function Swatch({ accent }: { accent: string | null }) {
  return <span className="sl-swatch" aria-hidden="true" style={accent ? { background: accent } : undefined} />;
}
