import type { ComposedPreview, SheetLayout } from "../../../api/contract";
import { LayoutThumb } from "../pickers";

export interface PageStripProps {
  layout: SheetLayout;
  page: number;
  /** The continuation page being looked at (its printed number), or null. */
  continuation: number | null;
  preview: ComposedPreview | null;
  onPage(i: number): void;
  onContinuation(number: number): void;
  onAdd(): void;
  onDuplicate(): void;
  onMove(delta: number): void;
  onRemove(): void;
}

/** Thumbnails of a layout's pages for LayoutThumb. */
export function thumbPages(layout: SheetLayout): { blocks: { kind: string; x: number; y: number; w: number; h: number }[] }[] {
  return layout.pages.map((pg) => ({ blocks: pg.blocks.map(({ kind, x, y, w, h }) => ({ kind, x, y, w, h })) }));
}

/**
 * The page strip (§11.1): each designed page, followed by the dashed continuation pages the preview made for it
 * (read-only), then Add. Page actions are undoable.
 */
export function PageStrip(p: PageStripProps) {
  const pages = thumbPages(p.layout);
  const conts = (p.preview?.pages ?? []).filter((x) => x.kind === "continuation");
  return (
    <div className="le-strip" role="toolbar" aria-label="Pages">
      {p.layout.pages.map((pg, i) => (
        <div key={pg.id} className="le-strip-item">
          <button type="button" className={`le-thumb${i === p.page && p.continuation === null ? " on" : ""}`}
            aria-current={i === p.page && p.continuation === null ? "page" : undefined}
            aria-label={`Page ${i + 1}, ${pg.role}`} onClick={() => p.onPage(i)}>
            <LayoutThumb pages={pages} page={i} width={40} />
            <span>{i + 1}</span>
          </button>
          {conts.filter((c) => c.index === i).map((c) => (
            <button key={c.number} type="button" className={`le-thumb cont${p.continuation === c.number ? " on" : ""}`}
              aria-label={`Page ${c.number}, continuation of page ${i + 1} (automatic, read-only)`}
              title="Made automatically for what does not fit. Read-only." onClick={() => p.onContinuation(c.number)}>
              <span className="le-cont-mark" aria-hidden="true">↪</span>
              <span>{c.number}</span>
            </button>
          ))}
        </div>
      ))}
      <button type="button" className="le-thumb add" onClick={p.onAdd} aria-label="Add a page">+</button>
      <span className="le-sep" />
      <button type="button" className="le-btn" onClick={p.onDuplicate}>Duplicate</button>
      <button type="button" className="le-btn" onClick={() => p.onMove(-1)} disabled={p.page === 0} aria-label="Move page earlier">◀</button>
      <button type="button" className="le-btn" onClick={() => p.onMove(1)} disabled={p.page >= p.layout.pages.length - 1} aria-label="Move page later">▶</button>
      <button type="button" className="le-btn" onClick={p.onRemove} disabled={p.layout.pages.length < 2}>Remove page</button>
    </div>
  );
}
