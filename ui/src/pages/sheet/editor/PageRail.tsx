/**
 * The page rail (§11 redesign): small thumbnails at the pane's right edge, only when more than one page is shown, numbered
 * in print order; continuation pages are dashed ↪ thumbnails. A thumbnail scrolls its page into view; right-click,
 * Shift+F10 or the context-menu key opens the page items of a designed page.
 */
import { type KeyboardEvent, type MouseEvent, useState } from "react";
import type { SheetLayout } from "../../../api/contract";
import { LayoutThumb } from "../pickers";
import { ContinuesIcon } from "./icons";
import { type MenuEntry, PopupMenu } from "./PopupMenu";
import { railLabel, type StackPage } from "./pageStack";

/** Rail thumbnail width (px). */
const THUMB_PX = 30;

/** Thumbnails of a layout's pages for LayoutThumb. */
export function thumbPages(layout: SheetLayout): { blocks: { kind: string; x: number; y: number; w: number; h: number }[] }[] {
  return layout.pages.map((pg) => ({ blocks: pg.blocks.map(({ kind, x, y, w, h }) => ({ kind, x, y, w, h })) }));
}

export interface PageRailProps {
  layout: SheetLayout;
  pages: StackPage[];
  /** The current layout page. */
  page: number;
  onGo(p: StackPage): void;
  /** The page items for a layout page (the ⋯ menu's). */
  pageEntries(index: number): MenuEntry[];
}

export function PageRail({ layout, pages, page, onGo, pageEntries }: PageRailProps) {
  const [menu, setMenu] = useState<{ index: number; key: string; x: number; y: number } | null>(null);
  if (pages.length < 2) return null;
  const thumbs = thumbPages(layout);
  const open = (p: StackPage, el: HTMLElement, at?: { x: number; y: number }) => {
    if (p.kind !== "designed") return;
    onGo(p);
    const r = el.getBoundingClientRect();
    setMenu({ index: p.index, key: p.key, x: at?.x ?? r.left - 4, y: at?.y ?? r.top });
  };
  const back = (key: string) => requestAnimationFrame(() => [...document.querySelectorAll<HTMLElement>(".le-rail [data-key]")].find((el) => el.dataset.key === key)?.focus());
  return (
    <nav className="le-rail" aria-label="Pages">
      {pages.map((p) => {
        const current = p.kind === "designed" && p.index === page;
        return (
          <button key={p.key} type="button" data-key={p.key} className={`le-rt${p.kind === "continuation" ? " cont" : ""}${p.number === null ? " off" : ""}`}
            aria-label={railLabel(p)} aria-current={current ? "page" : undefined} aria-keyshortcuts={p.kind === "designed" ? "Shift+F10" : undefined}
            onClick={() => onGo(p)}
            onContextMenu={(e: MouseEvent<HTMLButtonElement>) => { if (p.kind !== "designed") return; e.preventDefault(); open(p, e.currentTarget, { x: e.clientX, y: e.clientY }); }}
            onKeyDown={(e: KeyboardEvent<HTMLButtonElement>) => {
              if (e.key === "ContextMenu" || (e.key === "F10" && e.shiftKey)) { e.preventDefault(); open(p, e.currentTarget); }
            }}>
            <span className="le-tp">
              {p.kind === "continuation" ? <ContinuesIcon /> : <LayoutThumb pages={thumbs} page={p.index} width={THUMB_PX} />}
            </span>
            <span className="le-rn" aria-hidden="true">{p.number ?? "–"}</span>
          </button>
        );
      })}
      {menu && (
        <PopupMenu label={`Page ${pages.find((p) => p.key === menu.key)?.number ?? menu.index + 1}`} entries={pageEntries(menu.index)}
          className="le-ctx-menu" style={{ position: "fixed", left: menu.x, top: menu.y, transform: "translateX(-100%)" }}
          onClose={() => { const k = menu.key; setMenu(null); back(k); }} />
      )}
    </nav>
  );
}
