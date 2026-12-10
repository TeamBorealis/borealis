import type { KeyboardEvent, PointerEvent } from "react";
import type { BlockReport, LayoutBlock, LayoutCatalogue } from "../../../api/contract";
import { cellRectPt, type PaperGeometry } from "./geometry";
import { arrangementName, arrangementOf, frameOf, kindName, kindOf, titleOf } from "./layoutOps";

export interface BlockViewProps {
  block: LayoutBlock;
  cat: LayoutCatalogue | null;
  geometry: PaperGeometry;
  report: BlockReport | undefined;
  /** The layout's base text size (for the "text shrunk" badge). */
  baseSize: number;
  selected: boolean;
  dragging: boolean;
  swapping: boolean;
  /** The engine drew the page under the blocks: draw only the outline and the controls. */
  overlayOnly: boolean;
  onPointerDown(e: PointerEvent<HTMLDivElement>, id: string, handle: string | null): void;
  onKeyDown(e: KeyboardEvent<HTMLDivElement>, id: string): void;
  onFocus(id: string): void;
  onRemove(id: string): void;
}

/** The badges a block's report asks for (§7): overflow, printed whole elsewhere, shrunk text. */
export function badgesOf(report: BlockReport | undefined, baseSize: number): { text: string; tone: "warn" | "small" | "bad" }[] {
  if (!report) return [];
  const out: { text: string; tone: "warn" | "small" | "bad" }[] = [];
  if (report.printedWholeOn !== null) out.push({ text: `⤵ printed in full on page ${report.printedWholeOn}`, tone: "bad" });
  else if (report.overflow > 0) out.push({ text: `+${report.overflow} → p.${report.continuesOn ?? "?"}`, tone: "warn" });
  if (report.fittedSize < baseSize - 1e-6) out.push({ text: `text ${report.fittedSize.toFixed(1)} pt`, tone: "small" });
  return out;
}

/** One block on the canvas: its frame and title from the layout, its badges from the engine's report. */
export function BlockView(p: BlockViewProps) {
  const { block: b, cat } = p;
  const r = cellRectPt(p.geometry, b);
  const name = kindName(cat, b.kind);
  const title = titleOf(cat, b);
  const frame = frameOf(cat, b);
  const arr = arrangementOf(cat, b);
  const known = !!kindOf(cat, b.kind);
  const badges = badgesOf(p.report, p.baseSize);
  const cls = ["le-blk", `fr-${frame}`, p.selected && "sel", p.dragging && "dragging", p.swapping && "swapping", p.overlayOnly && "overlay", !known && "unknown"].filter(Boolean).join(" ");
  const label = `${name}, column ${b.x + 1}, row ${b.y + 1}, ${b.w} by ${b.h} cells${badges.length ? `. ${badges.map((x) => x.text.replace(/[⤵→]/g, "")).join(". ")}` : ""}`;
  return (
    <div
      className={cls}
      data-id={b.id}
      data-kind={b.kind}
      tabIndex={0}
      role="group"
      aria-roledescription="block"
      aria-label={label}
      title={p.report?.warnings.join("\n") || undefined}
      style={{ left: `${r.x}pt`, top: `${r.y}pt`, width: `${r.w}pt`, height: `${r.h}pt` }}
      onPointerDown={(e) => p.onPointerDown(e, b.id, (e.target as HTMLElement).dataset.h ?? null)}
      onKeyDown={(e) => p.onKeyDown(e, b.id)}
      onFocus={() => p.onFocus(b.id)}
    >
      {!p.overlayOnly && title !== null && <div className="bt"><span>{title}</span></div>}
      {!p.overlayOnly && (
        <div className="bb">
          <span className="le-blk-kind">{known ? `${name} · ${arrangementName(cat, b.kind, arr)}` : name}</span>
        </div>
      )}
      <span className="le-tag" aria-hidden="true">{name} · {b.w}×{b.h}</span>
      {p.selected && (
        <button type="button" className="le-xdel" tabIndex={-1} aria-label={`Remove ${name}`} title={`Remove ${name}`}
          onPointerDown={(e) => e.stopPropagation()} onClick={(e) => { e.stopPropagation(); p.onRemove(b.id); }}>×</button>
      )}
      {p.selected && <>
        <span className="le-h le-h-e" data-h="e" aria-hidden="true" />
        <span className="le-h le-h-s" data-h="s" aria-hidden="true" />
        <span className="le-h le-h-se" data-h="se" aria-hidden="true" />
      </>}
      {badges.length > 0 && (
        <span className="le-badges" aria-hidden="true">
          {badges.map((x) => <span key={x.text} className={`le-badge ${x.tone}`}>{x.text}</span>)}
        </span>
      )}
    </div>
  );
}
