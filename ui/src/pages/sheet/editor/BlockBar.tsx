/**
 * The small bar on the selected block (§11 redesign, variant A): its arrangement, More (a disclosure whose panel opens
 * beside the bar) and remove. It is drawn over the page at screen size, above the block, or below it when the block
 * starts at the top of the page. Enter on a block puts the focus here; Esc goes back to the block. More closes on its
 * toggle, on a click outside the bar, and on Esc wherever the focus is (B-240).
 */
import { type KeyboardEvent, type RefObject, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { ArrangementInfo, BlockReport, LayoutBlock, LayoutCatalogue, SheetLayout } from "../../../api/contract";
import { BlockMore } from "./BlockMore";
import { BinIcon, DotsIcon } from "./icons";
import { betterArrangement } from "./inspectorState";
import { PANEL_MARGIN_PX, placeMore, placeOffBar, shiftAcross, visibleAcross, visibleRoom, type MorePlacement } from "./morePlacement";
import { arrangementOf, kindName, kindOf } from "./layoutOps";
import { PopupMenu, type MenuEntry } from "./PopupMenu";
import type { PtRect } from "./printedRects";
import { PX_PER_PT } from "./zoom";

/** Bar height and its gap to the block (px). */
const BAR_PX = 30;
const BAR_GAP_PX = 8;

/** Where More is drawn: moved up and left (px), its height cap, and whether it still reaches over the page rail. */
interface MoreSpot extends MorePlacement {
  shift: number;
  overRail: boolean;
}

const AT_REST: MoreSpot = { lift: 0, maxHeight: null, shift: 0, overRail: false };

/** The room across the editor's scroller for More: it ends at the page rail, when one shows. */
function acrossOf(scroller: Element) {
  const box = scroller.getBoundingClientRect();
  const rail = scroller.parentElement?.querySelector(".le-rail")?.getBoundingClientRect() ?? null;
  const railLeft = rail && rail.width > 0 ? rail.left : null;
  return { room: visibleAcross(box, box.left + scroller.clientLeft + scroller.clientWidth, railLeft, window.innerWidth), railLeft };
}

export function arrangementLabel(a: ArrangementInfo): string {
  return `${a.classic && !a.name.startsWith("Classic") ? "Classic: " : ""}${a.name}`;
}

/**
 * The arrangement menu: the better-fitting one first, marked (§11.2.8), then the rest in catalogue order. `betterId` is the
 * engine's measured pick for this character (null: none fits better); without it, the comfortable sizes decide.
 */
export function arrangementEntries(layout: SheetLayout, b: LayoutBlock, cat: LayoutCatalogue | null, pick: (a: ArrangementInfo) => void,
  betterId?: string | null): MenuEntry[] {
  const all = kindOf(cat, b.kind)?.arrangements ?? [];
  const current = arrangementOf(cat, b);
  const better = betterId === undefined ? betterArrangement(layout, b, cat) : all.find((a) => a.id === betterId && a.id !== current) ?? null;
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
  /** The engine's measured "fits better" arrangement for this block as it is now (null: none). */
  measureBetter?(): Promise<string | null>;
}

/** The engine's "fits better" pick for the block as it is: undefined until it is known (or with no engine to ask). */
function useBetter(layout: SheetLayout, b: LayoutBlock, measure: (() => Promise<string | null>) | undefined): string | null | undefined {
  const [known, setKnown] = useState<{ for: LayoutBlock; layout: SheetLayout; id: string | null } | null>(null);
  const ask = useRef(measure);
  ask.current = measure;
  useEffect(() => {
    const go = ask.current;
    if (!go) return;
    let live = true;
    go().then((id) => { if (live) setKnown({ for: b, layout, id }); }, () => { if (live) setKnown({ for: b, layout, id: null }); });
    return () => { live = false; };
  }, [layout, b]);
  if (!measure) return undefined;
  return known && known.for === b && known.layout === layout ? known.id : null;
}

export function BlockBar(p: BlockBarProps) {
  const { block: b, cat } = p;
  const [menu, setMenu] = useState(false);
  const [more, setMore] = useState(false);
  const [flip, setFlip] = useState(false);
  const [place, setPlace] = useState<MoreSpot>(AT_REST);
  const liftRef = useRef(0);
  const shiftRef = useRef(0);
  const moreRef = useRef<HTMLButtonElement>(null);
  const panelRef = useRef<HTMLDivElement>(null);
  const rootRef = useRef<HTMLDivElement>(null);
  const name = kindName(cat, b.kind);
  const kind = kindOf(cat, b.kind);
  const arr = kind?.arrangements.find((a) => a.id === arrangementOf(cat, b));
  const betterId = useBetter(p.layout, b, p.measureBetter);
  const r = p.rect;
  const below = r.y * p.scale * PX_PER_PT < BAR_PX + BAR_GAP_PX;
  const top = below ? `calc(${(r.y + r.h) * p.scale}pt + ${BAR_GAP_PX}px)` : `calc(${r.y * p.scale}pt - ${BAR_PX + BAR_GAP_PX}px)`;

  // More opens beside the bar; when that would leave the pane or reach the page rail it opens under the bar instead. It
  // then stays inside the visible area (morePlacement.ts): moved up, and scrolling inside when it is taller than the room;
  // moved left to end before the rail. Opened under the bar, it never moves up over the bar, so its toggle stays in reach
  // (B-240): it goes above the bar instead when there is more room there. Measured again when its content or the window
  // changes size (a new report adds a warning, a smaller window).
  useLayoutEffect(() => {
    if (!more) { setFlip(false); setPlace(AT_REST); liftRef.current = 0; shiftRef.current = 0; return; }
    const panel = panelRef.current;
    const pane = panel?.closest(".le-scroll");
    if (!panel || !pane) return;
    const r = panel.getBoundingClientRect();
    if (!flip && r.right > acrossOf(pane).room.right - PANEL_MARGIN_PX) { setFlip(true); return; }
    const measure = () => {
      // The natural place: where the panel is now, plus the lift and shift it already has.
      const now = panel.getBoundingClientRect();
      const top = now.top + liftRef.current;
      const left = now.left + shiftRef.current;
      const { room, railLeft } = acrossOf(pane);
      const shift = shiftAcross(left, now.width, room);
      const overRail = railLeft !== null && left - shift + now.width > railLeft;
      const tall = visibleRoom(pane.getBoundingClientRect(), window.innerHeight);
      const bar = panel.parentElement?.getBoundingClientRect();
      const v = flip && bar ? placeOffBar(top, panel.scrollHeight, bar, tall) : placeMore(top, panel.scrollHeight, tall);
      const next = { ...v, shift, overRail };
      liftRef.current = next.lift;
      shiftRef.current = shift;
      setPlace((cur) => (cur.lift === next.lift && cur.maxHeight === next.maxHeight && cur.shift === next.shift && cur.overRail === next.overRail ? cur : next));
    };
    measure();
    window.addEventListener("resize", measure);
    const ro = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(measure);
    ro?.observe(panel.firstElementChild ?? panel);
    return () => { window.removeEventListener("resize", measure); ro?.disconnect(); };
  }, [more, flip]);

  // B-240: a click outside the bar closes More, and so does Esc while the focus is not in the bar (WebKit does not focus a
  // clicked button, so after a click on the toggle the focus is often still on the page). Esc inside the bar is onKey's.
  useEffect(() => {
    if (!more) return;
    const away = (e: PointerEvent) => { if (!(e.target instanceof Node && rootRef.current?.contains(e.target))) setMore(false); };
    const esc = (e: globalThis.KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      e.preventDefault();
      setMore(false);
      if (!document.activeElement || document.activeElement === document.body) rootRef.current?.querySelector<HTMLButtonElement>("[data-more-toggle]")?.focus();
    };
    document.addEventListener("pointerdown", away, true);
    window.addEventListener("keydown", esc);
    return () => { document.removeEventListener("pointerdown", away, true); window.removeEventListener("keydown", esc); };
  }, [more]);

  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key !== "Escape") return;
    e.preventDefault();
    e.stopPropagation();
    setMore(false);
    p.onBack();
  };

  return (
    <div ref={rootRef} className="le-bar" role="toolbar" aria-label={name} style={{ left: `calc(${r.x * p.scale}pt - 2px)`, top }} onKeyDown={onKey}>
      {kind && (
        <span className="le-bar-pop">
          <button ref={p.barRef} type="button" className="le-barb" aria-expanded={menu} aria-label={`Arrangement: ${arr ? arrangementLabel(arr) : ""}`}
            onClick={() => setMenu((m) => !m)}>
            {arr ? arrangementLabel(arr) : "Arrangement"}<span className="sl-caret" aria-hidden="true">▾</span>
          </button>
          {menu && (
            <PopupMenu label="Arrangement" entries={arrangementEntries(p.layout, b, cat, (a) => p.onChange({ arrangement: a.id }, `Arrangement: ${a.name}.`), betterId)}
              onClose={() => { setMenu(false); p.barRef.current?.focus(); }} />
          )}
        </span>
      )}
      {kind && <span className="le-bar-sep" aria-hidden="true" />}
      <button ref={kind ? moreRef : p.barRef} type="button" className="le-barb ico" aria-label={`More options for ${name}`} aria-expanded={more}
        data-more-toggle title="More options" onClick={() => setMore((m) => !m)}><DotsIcon /></button>
      <span className="le-bar-sep" aria-hidden="true" />
      <button type="button" className="le-barb ico" aria-label={`Remove ${name}`} title={`Remove ${name}`} onClick={p.onRemove}><BinIcon /></button>
      {more && (
        <div ref={panelRef} className={`le-more${flip ? " flip" : ""}${place.overRail ? " over-rail" : ""}`} role="group" aria-label={`More options for ${name}`}
          style={{ ...(place.lift || place.shift ? { transform: `translate(${-place.shift}px, ${-place.lift}px)` } : {}), ...(place.maxHeight !== null ? { maxHeight: `${place.maxHeight}px` } : {}) }}>
          <div className="le-more-body"><BlockMore layout={p.layout} block={b} cat={cat} report={p.report} onChange={p.onChange} /></div>
        </div>
      )}
    </div>
  );
}
