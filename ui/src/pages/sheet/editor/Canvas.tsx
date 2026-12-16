import { type KeyboardEvent, type ReactNode, useMemo } from "react";
import type { BlockReport, LayoutCatalogue, LayoutPage } from "../../../api/contract";
import { framePageArt } from "../previewFrame";
import { BlockView } from "./BlockView";
import { chipSpots, type ChipSpot } from "./chips";
import { ContinuesIcon } from "./icons";
import { continuesOn } from "./previewPages";
import { cellRectPt, readingOrder, type PaperGeometry } from "./geometry";
import { gapLine, type StackPage } from "./pageStack";
import type { PtRect } from "./printedRects";
import type { Ghost, useBlockDrag } from "./useBlockDrag";

export interface CanvasProps {
  stack: StackPage;
  /** The layout page (null for a continuation page, which is read-only). */
  page: LayoutPage | null;
  cat: LayoutCatalogue | null;
  geometry: PaperGeometry;
  scale: number;
  /** Reports of the blocks on this page, by block id. */
  reports: ReadonlyMap<string, BlockReport>;
  /** Where each block of this page is drawn (its printed rectangle, `printedRects.ts`), by block id. */
  rects: ReadonlyMap<string, PtRect>;
  baseSize: number;
  selected: string | null;
  classic: boolean;
  ink: boolean;
  /** The Dark sheet theme (S17): the page, its outlines, ghosts, chips and the block bar are drawn for a dark page. */
  dark: boolean;
  accent: string;
  drag: ReturnType<typeof useBlockDrag>;
  /** Ghosts to draw on this page (a drag, a new block, the Add block list's highlighted item). */
  ghosts: Ghost[];
  pageEl(el: HTMLDivElement | null): void;
  onBlockKey(e: KeyboardEvent<HTMLDivElement>, id: string): void;
  onSelect(id: string | null): void;
  /** The engine's page has been drawn under the blocks. */
  onArtLoad?(): void;
  /**
   * The Sheet preview's first page held over this page while Edit layout opens (`openState.ts`): drawn in the page's own
   * box, so it is exactly where and as large as the page; `onLoad` once it is drawn.
   */
  held?: { html: string; onLoad(): void } | null;
  /** Drawn over the page at screen size (the selected block's bar). */
  children?: ReactNode;
}

function GhostView({ g, geometry }: { g: Ghost; geometry: PaperGeometry }) {
  const r = g.at ?? cellRectPt(geometry, g.rect);
  return (
    <div className={`le-ghost ${g.tone}`} data-ghost={g.tone} style={{ left: `${r.x}pt`, top: `${r.y}pt`, width: `${r.w}pt`, height: `${r.h}pt` }}>
      <span className="le-glb">{g.label}</span>
    </div>
  );
}

/** A ↪ chip just off the paper beside its block (`chips.ts`): the page the block continues on. */
function ContinuesChip({ block, page, spot, width }: { block: string; page: number; spot: ChipSpot; width: number }) {
  const at = spot.side === "left" ? { right: `${width - spot.edge}pt` } : { left: `${spot.edge}pt` };
  return (
    <span className={`le-chip-cont ${spot.side}`} data-continues={page} data-block={block} aria-hidden="true" style={{ top: `${spot.top}pt`, ...at }}>
      <ContinuesIcon />{page}
    </span>
  );
}

/** The engine's HTML of a page, drawn under the block outlines; `onLoad` once it is drawn. */
function PageArt({ html, onLoad }: { html: string; onLoad?: () => void }) {
  const doc = useMemo(() => (html ? framePageArt(html) : ""), [html]);
  if (!doc) return null;
  return <iframe className="le-page-art" title="Page preview" sandbox="" srcDoc={doc} tabIndex={-1} aria-hidden="true" onLoad={onLoad} />;
}

/** The held picture: the preview's document drawn as one page (its first), over the blocks until the page is drawn. */
function HeldArt({ html, onLoad }: { html: string; onLoad(): void }) {
  const doc = useMemo(() => framePageArt(html), [html]);
  return <iframe className="le-held-art" data-testid="le-held" title="Sheet preview (held)" sandbox="" srcDoc={doc} tabIndex={-1} aria-hidden="true" onLoad={onLoad} />;
}

function pageName(s: StackPage): string {
  if (s.kind === "continuation") return `Page ${s.number ?? "?"}, continues page ${s.from ?? "?"} (automatic, read-only)`;
  return s.number !== null ? `Page ${s.number}` : `Layout page ${s.index + 1} (not printed)`;
}

/**
 * One page of the stack, at paper size and scaled to the zoom, with the quiet line above it when it is a continuation or
 * does not print. The grid is never drawn (S12): blocks, their controls and the drag ghosts are the only marks.
 */
export function Canvas(p: CanvasProps) {
  const g = p.geometry;
  const cont = p.stack.kind === "continuation";
  const html = p.stack.html;
  const gap = gapLine(p.stack);
  const cls = ["le-page", p.classic && "classic", p.ink && "ink", cont && "cont"].filter(Boolean).join(" ");
  const blocks = p.page?.blocks;
  const chips = useMemo(() => {
    const pages = new Map<string, number>();
    const rects = new Map<string, PtRect>();
    for (const b of cont ? [] : blocks ?? []) {
      const n = continuesOn(p.reports.get(b.id));
      if (n === null) continue;
      pages.set(b.id, n);
      rects.set(b.id, p.rects.get(b.id) ?? cellRectPt(g, b));
    }
    return [...chipSpots(rects, g)].map(([id, spot]) => ({ id, spot, page: pages.get(id) ?? 0 }));
  }, [blocks, cont, g, p.reports, p.rects]);
  const style = { width: `${g.width}pt`, height: `${g.height}pt`, transform: `scale(${p.scale})`, ["--le-accent" as string]: p.accent, ["--le-scale" as string]: String(p.scale) };
  return (
    <div className="le-sheet" data-page={p.stack.index} data-kind={p.stack.kind} data-key={p.stack.key}>
      <p className="le-gap" aria-hidden={gap ? undefined : "true"}>{gap}</p>
      <div className={p.dark ? "le-stage dark" : "le-stage"} style={{ width: `${g.width * p.scale}pt`, height: `${g.height * p.scale}pt` }}>
        <div
          ref={p.pageEl}
          className={cls}
          style={style}
          data-paper={g.height > 800 ? "a4" : "letter"}
          aria-label={pageName(p.stack)}
          role="region"
          tabIndex={-1}
          onPointerDown={(e) => { if (e.target === e.currentTarget) p.onSelect(null); }}
        >
          <PageArt html={html} onLoad={p.onArtLoad} />
          {!cont && p.page && readingOrder(p.page.blocks, p.page.order).map((b) => (
            <BlockView
              key={b.id}
              block={b}
              cat={p.cat}
              rect={p.rects.get(b.id) ?? cellRectPt(g, b)}
              report={p.reports.get(b.id)}
              baseSize={b.fit?.base ?? p.baseSize}
              selected={p.selected === b.id}
              dragging={p.drag.dragging?.id === b.id}
              swapping={p.drag.dragging?.id === b.id && p.drag.dragging.swapping}
              overlayOnly={html.length > 0}
              onPointerDown={p.drag.onPointerDown}
              onKeyDown={p.onBlockKey}
              onFocus={(id) => { if (p.selected !== id) p.onSelect(id); }}
            />
          ))}
          {p.ghosts.map((x) => <GhostView key={x.key} g={x} geometry={g} />)}
          {p.held ? <HeldArt html={p.held.html} onLoad={p.held.onLoad} /> : null}
        </div>
        {chips.length > 0 && (
          <div className="le-chips" aria-hidden="true" style={{ width: `${g.width}pt`, height: `${g.height}pt`, transform: `scale(${p.scale})`, ["--le-scale" as string]: String(p.scale) }}>
            {chips.map((c) => <ContinuesChip key={c.id} block={c.id} page={c.page} spot={c.spot} width={g.width} />)}
          </div>
        )}
        {p.children}
      </div>
    </div>
  );
}
