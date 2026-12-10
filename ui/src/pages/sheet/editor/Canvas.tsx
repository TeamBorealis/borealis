import type { KeyboardEvent, RefObject } from "react";
import type { BlockReport, ComposedPreview, LayoutCatalogue, LayoutPage, PreviewPage } from "../../../api/contract";
import { BlockView } from "./BlockView";
import { cellRectPt, readingOrder, type PaperGeometry } from "./geometry";
import type { Ghost, useBlockDrag } from "./useBlockDrag";

export interface CanvasProps {
  page: LayoutPage | null;
  pageIndex: number;
  /** A continuation page is shown instead (read-only). */
  continuation: PreviewPage | null;
  cat: LayoutCatalogue | null;
  geometry: PaperGeometry;
  scale: number;
  preview: ComposedPreview | null;
  /** Reports of the blocks on this page, by block id. */
  reports: ReadonlyMap<string, BlockReport>;
  baseSize: number;
  selected: string | null;
  classic: boolean;
  ink: boolean;
  accent: string;
  pageRef: RefObject<HTMLDivElement>;
  drag: ReturnType<typeof useBlockDrag>;
  extraGhosts: Ghost[];
  onBlockKey(e: KeyboardEvent<HTMLDivElement>, id: string): void;
  onSelect(id: string | null): void;
  onRemove(id: string): void;
}

function GhostView({ g, geometry }: { g: Ghost; geometry: PaperGeometry }) {
  const r = cellRectPt(geometry, g.rect);
  return (
    <div className={`le-ghost ${g.tone}`} data-ghost={g.tone} style={{ left: `${r.x}pt`, top: `${r.y}pt`, width: `${r.w}pt`, height: `${r.h}pt` }}>
      <span className="le-glb">{g.label}</span>
    </div>
  );
}

/** The engine's HTML of a page (nothing yet from the provisional engine), drawn under the block outlines. */
function PageArt({ html }: { html: string }) {
  if (!html) return null;
  return <iframe className="le-page-art" title="Page preview" sandbox="" srcDoc={html} tabIndex={-1} aria-hidden="true" />;
}

/**
 * The page being edited, at paper size and scaled to the zoom. The grid is never drawn (S12): blocks, their controls and
 * the drag ghosts are the only marks on the page.
 */
export function Canvas(p: CanvasProps) {
  const g = p.geometry;
  const designedIndex = p.preview?.pages.findIndex((x) => x.kind === "designed" && x.index === p.pageIndex) ?? -1;
  const html = p.continuation ? p.continuation.html : designedIndex >= 0 ? p.preview!.pages[designedIndex]!.html : "";
  const cls = ["le-page", p.classic && "classic", p.ink && "ink", p.continuation && "cont"].filter(Boolean).join(" ");
  const style = { width: `${g.width}pt`, height: `${g.height}pt`, transform: `scale(${p.scale})`, ["--le-accent" as string]: p.accent };
  return (
    <div className="le-stage" style={{ width: `${g.width * p.scale}pt`, height: `${g.height * p.scale}pt` }}>
      <div
        ref={p.pageRef}
        className={cls}
        style={style}
        data-paper={g.height > 800 ? "a4" : "letter"}
        aria-label={p.continuation ? `Page ${p.continuation.number}, continuation (automatic, read-only)` : `Page ${p.pageIndex + 1}`}
        role="region"
        tabIndex={-1}
        onPointerDown={(e) => { if (e.target === e.currentTarget) p.onSelect(null); }}
      >
        <PageArt html={html} />
        {p.continuation && (
          <p className="le-cont-note">This page is made automatically for what does not fit on page {p.continuation.index + 1}. It cannot be edited.</p>
        )}
        {!p.continuation && p.page && readingOrder(p.page.blocks, p.page.order).map((b) => (
          <BlockView
            key={b.id}
            block={b}
            cat={p.cat}
            geometry={g}
            report={p.reports.get(b.id)}
            baseSize={b.fit?.base ?? p.baseSize}
            selected={p.selected === b.id}
            dragging={p.drag.dragging?.id === b.id}
            swapping={p.drag.dragging?.id === b.id && p.drag.dragging.swapping}
            overlayOnly={html.length > 0}
            onPointerDown={p.drag.onPointerDown}
            onKeyDown={p.onBlockKey}
            onFocus={(id) => { if (p.selected !== id) p.onSelect(id); }}
            onRemove={p.onRemove}
          />
        ))}
        {[...p.drag.ghosts, ...p.extraGhosts].map((x) => <GhostView key={x.key} g={x} geometry={g} />)}
      </div>
    </div>
  );
}
