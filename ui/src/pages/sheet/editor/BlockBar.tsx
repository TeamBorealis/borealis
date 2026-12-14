/**
 * The small bar on the selected block (§11 redesign, variant A): its arrangement, More (a disclosure whose panel opens
 * beside the bar) and remove. It is drawn over the page at screen size, above the block, or below it when the block
 * starts at the top of the page. Enter on a block puts the focus here; Esc goes back to the block.
 */
import { type KeyboardEvent, type RefObject, useLayoutEffect, useRef, useState } from "react";
import type { ArrangementInfo, BlockReport, LayoutBlock, LayoutCatalogue, SheetLayout } from "../../../api/contract";
import { BlockMore } from "./BlockMore";
import { BinIcon, DotsIcon } from "./icons";
import { betterArrangement } from "./inspectorState";
import { arrangementOf, kindName, kindOf } from "./layoutOps";
import { PopupMenu, type MenuEntry } from "./PopupMenu";
import type { PtRect } from "./printedRects";
import { PX_PER_PT } from "./zoom";

/** Bar height and its gap to the block (px). */
const BAR_PX = 30;
const BAR_GAP_PX = 8;
/** Least room between More and the pane's edges (px). */
const PANEL_MARGIN_PX = 8;

export function arrangementLabel(a: ArrangementInfo): string {
  return `${a.classic && !a.name.startsWith("Classic") ? "Classic: " : ""}${a.name}`;
}

/** The arrangement menu: the better-fitting one first, marked (§11.2.8), then the rest in catalogue order. */
export function arrangementEntries(layout: SheetLayout, b: LayoutBlock, cat: LayoutCatalogue | null, pick: (a: ArrangementInfo) => void): MenuEntry[] {
  const all = kindOf(cat, b.kind)?.arrangements ?? [];
  const better = betterArrangement(layout, b, cat);
  const current = arrangementOf(cat, b);
  const ordered = better ? [better, ...all.filter((a) => a.id !== better.id)] : all;
  return ordered.map((a) => ({
    id: a.id,
    label: `${arrangementLabel(a)}${a.id === better?.id ? " (fits better)" : ""}`,
    role: "menuitemradio" as const,
    checked: a.id === current,
    onSelect: () => { if (a.id !== current) pick(a); },
  }));
}

export interface BlockBarProps {
  layout: SheetLayout;
  block: LayoutBlock;
  cat: LayoutCatalogue | null;
  report: BlockReport | undefined;
  /** Where the block is drawn (its printed rectangle): the bar sits above it. */
  rect: PtRect;
  scale: number;
  /** The bar's first control (Enter on the block focuses it). */
  barRef: RefObject<HTMLButtonElement>;
  onChange(patch: Partial<LayoutBlock>, message?: string): void;
  onRemove(): void;
  /** Esc: back to the block. */
  onBack(): void;
}

export function BlockBar(p: BlockBarProps) {
  const { block: b, cat } = p;
  const [menu, setMenu] = useState(false);
  const [more, setMore] = useState(false);
  const [flip, setFlip] = useState(false);
  const [lift, setLift] = useState(0);
  const moreRef = useRef<HTMLButtonElement>(null);
  const panelRef = useRef<HTMLDivElement>(null);
  const name = kindName(cat, b.kind);
  const kind = kindOf(cat, b.kind);
  const arr = kind?.arrangements.find((a) => a.id === arrangementOf(cat, b));
  const r = p.rect;
  const below = r.y * p.scale * PX_PER_PT < BAR_PX + BAR_GAP_PX;
  const top = below ? `calc(${(r.y + r.h) * p.scale}pt + ${BAR_GAP_PX}px)` : `calc(${r.y * p.scale}pt - ${BAR_PX + BAR_GAP_PX}px)`;

  // More opens beside the bar; when that would leave the pane it opens under the bar instead, and it moves up as far as
  // needed to stay above the pane's bottom edge (never above its top).
  useLayoutEffect(() => {
    if (!more) { setFlip(false); setLift(0); return; }
    const panel = panelRef.current;
    const pane = panel?.closest(".le-scroll");
    if (!panel || !pane) return;
    const box = pane.getBoundingClientRect();
    const r = panel.getBoundingClientRect();
    if (!flip && r.right > box.right) { setFlip(true); return; }
    const over = r.bottom + lift - (box.bottom - PANEL_MARGIN_PX);
    setLift(over > 0 ? Math.min(over, Math.max(0, r.top + lift - box.top - PANEL_MARGIN_PX)) : 0);
    // Measured once per opening and placement.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [more, flip]);

  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key !== "Escape") return;
    e.preventDefault();
    e.stopPropagation();
    setMore(false);
    p.onBack();
  };

  return (
    <div className="le-bar" role="toolbar" aria-label={name} style={{ left: `calc(${r.x * p.scale}pt - 2px)`, top }} onKeyDown={onKey}>
      {kind && (
        <span className="le-bar-pop">
          <button ref={p.barRef} type="button" className="le-barb" aria-expanded={menu} aria-label={`Arrangement: ${arr ? arrangementLabel(arr) : ""}`}
            onClick={() => setMenu((m) => !m)}>
            {arr ? arrangementLabel(arr) : "Arrangement"}<span className="sl-caret" aria-hidden="true">▾</span>
          </button>
          {menu && (
            <PopupMenu label="Arrangement" entries={arrangementEntries(p.layout, b, cat, (a) => p.onChange({ arrangement: a.id }, `Arrangement: ${a.name}.`))}
              onClose={() => { setMenu(false); p.barRef.current?.focus(); }} />
          )}
        </span>
      )}
      {kind && <span className="le-bar-sep" aria-hidden="true" />}
      <button ref={kind ? moreRef : p.barRef} type="button" className="le-barb ico" aria-label={`More options for ${name}`} aria-expanded={more}
        title="More options" onClick={() => setMore((m) => !m)}><DotsIcon /></button>
      <span className="le-bar-sep" aria-hidden="true" />
      <button type="button" className="le-barb ico" aria-label={`Remove ${name}`} title={`Remove ${name}`} onClick={p.onRemove}><BinIcon /></button>
      {more && (
        <div ref={panelRef} className={`le-more${flip ? " flip" : ""}`} role="group" aria-label={`More options for ${name}`} style={lift ? { transform: `translateY(${-lift}px)` } : undefined}>
          <BlockMore layout={p.layout} block={b} cat={cat} report={p.report} onChange={p.onChange} />
        </div>
      )}
    </div>
  );
}
