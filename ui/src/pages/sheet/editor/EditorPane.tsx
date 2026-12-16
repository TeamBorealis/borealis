/**
 * The editor's pane (§11 redesign): the preview page's dark pane with the pages stacked on white paper, scrolling like the
 * preview, and the page rail at its right edge when there is more than one page. Zoom opens at Fit page; a pinch (wheel
 * with Ctrl) zooms. Scrolling makes the page in the middle of the pane the current one, unless a block is selected or
 * has the focus (its page is the current one then).
 */
import { type KeyboardEvent, type ReactNode, type RefObject, useEffect, useRef } from "react";
import type { ComposedPreview, LayoutCatalogue, SheetLayout } from "../../../api/contract";
import { Canvas } from "./Canvas";
import type { PaperGeometry } from "./geometry";
import type { MenuEntry } from "./PopupMenu";
import { PageRail } from "./PageRail";
import type { StackPage } from "./pageStack";
import { reportsOf } from "./previewPages";
import type { PtRect } from "./printedRects";
import type { Ghost, useBlockDrag } from "./useBlockDrag";

export interface EditorPaneProps {
  scrollRef: RefObject<HTMLDivElement>;
  layout: SheetLayout;
  preview: ComposedPreview | null;
  /** Where the blocks of a layout page are drawn (their printed rectangles), by block id. */
  rectsOf(page: number): ReadonlyMap<string, PtRect>;
  stack: StackPage[];
  /** The page rail shows (more than one page): the pages are centred in the room left of it. */
  rail: boolean;
  /** The current layout page. */
  page: number;
  selected: string | null;
  cat: LayoutCatalogue | null;
  geometry: PaperGeometry;
  scale: number;
  classic: boolean;
  ink: boolean;
  /** The Dark sheet theme (S17): the editor's marks are drawn for a dark page. */
  dark: boolean;
  accent: string;
  drag: ReturnType<typeof useBlockDrag>;
  /** Ghosts to draw, by layout page. */
  ghostsOf(page: number): Ghost[];
  /** The selected block's bar, drawn on its page. */
  bar: ReactNode;
  pageEl(index: number, el: HTMLDivElement | null): void;
  onBlockKey(e: KeyboardEvent<HTMLDivElement>, id: string): void;
  onSelect(page: number, id: string | null): void;
  /** The page in the middle of the pane after a scroll. */
  onScrolledTo(page: number): void;
  onGo(p: StackPage): void;
  onPinch(deltaY: number): void;
  pageEntries(index: number): MenuEntry[];
  /** The engine's first page has been drawn. */
  onArtLoad(): void;
  /** The Sheet preview's first page, held over the first page while Edit layout opens (null: not held). */
  held: { html: string; onLoad(): void } | null;
}

/** The layout page whose sheet covers the middle of the scroller, or null. */
function middlePage(scroller: HTMLElement): number | null {
  const box = scroller.getBoundingClientRect();
  const mid = box.top + box.height / 2;
  let best: { page: number; dist: number } | null = null;
  for (const el of scroller.querySelectorAll<HTMLElement>(".le-sheet")) {
    const r = el.getBoundingClientRect();
    if (r.height <= 0) continue;
    const dist = mid < r.top ? r.top - mid : mid > r.bottom ? mid - r.bottom : 0;
    if (!best || dist < best.dist) best = { page: Number(el.dataset.page), dist };
  }
  return best?.page ?? null;
}

export function EditorPane(p: EditorPaneProps) {
  const frame = useRef(0);
  const live = useRef(p);
  live.current = p;

  // A pinch arrives as a wheel event with Ctrl; React's wheel listener is passive, so it is added here.
  useEffect(() => {
    const el = p.scrollRef.current;
    if (!el) return;
    const wheel = (e: WheelEvent) => { if (!e.ctrlKey) return; e.preventDefault(); live.current.onPinch(e.deltaY); };
    el.addEventListener("wheel", wheel, { passive: false });
    return () => el.removeEventListener("wheel", wheel);
  }, [p.scrollRef]);
  useEffect(() => () => cancelAnimationFrame(frame.current), []);

  const onScroll = () => {
    cancelAnimationFrame(frame.current);
    frame.current = requestAnimationFrame(() => {
      const el = live.current.scrollRef.current;
      const at = el ? middlePage(el) : null;
      if (at !== null) live.current.onScrolledTo(at);
    });
  };

  return (
    <div className={`v4-sheet-pane le-pane${p.rail ? " has-rail" : ""}`}>
      <div className="le-scroll" ref={p.scrollRef} onScroll={onScroll}
        onPointerDown={(e) => { if (e.target === e.currentTarget || (e.target as HTMLElement).classList.contains("le-sheet")) p.onSelect(p.page, null); }}>
        {p.stack.map((s) => {
          const designed = s.kind === "designed";
          const lp = designed ? p.layout.pages[s.index] ?? null : null;
          const mine = designed && s.index === p.page;
          return (
            <Canvas
              key={s.key}
              stack={s}
              page={lp}
              cat={p.cat}
              geometry={p.geometry}
              scale={p.scale}
              reports={designed ? reportsOf(p.preview, p.layout, s.index) : new Map()}
              rects={designed ? p.rectsOf(s.index) : new Map()}
              baseSize={p.layout.text.base}
              selected={mine ? p.selected : null}
              classic={p.layout.style === "classic" || p.classic}
              ink={p.ink}
              dark={p.dark}
              accent={p.accent}
              drag={p.drag}
              ghosts={designed ? p.ghostsOf(s.index) : []}
              pageEl={(el) => { if (designed) p.pageEl(s.index, el); }}
              onArtLoad={s === p.stack[0] ? p.onArtLoad : undefined}
              held={s === p.stack[0] ? p.held : null}
              onBlockKey={p.onBlockKey}
              onSelect={(id) => p.onSelect(s.index, id)}
            >
              {mine ? p.bar : null}
            </Canvas>
          );
        })}
      </div>
      <PageRail layout={p.layout} pages={p.stack} page={p.page} onGo={p.onGo} pageEntries={p.pageEntries} />
    </div>
  );
}
