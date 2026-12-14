import type { KeyboardEvent, PointerEvent } from "react";
import type { BlockReport, LayoutBlock, LayoutCatalogue } from "../../../api/contract";
import { ContinuesIcon } from "./icons";
import { arrangementName, arrangementOf, frameOf, kindName, kindOf, titleOf } from "./layoutOps";
import type { PtRect } from "./printedRects";

export interface BlockViewProps {
  block: LayoutBlock;
  cat: LayoutCatalogue | null;
  /** Where the block is drawn: the rectangle it printed in (flexible edges move it off its cells), else its cells. */
  rect: PtRect;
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

/** The page a block continues on, for its small ↪ chip (§11 redesign), or null when everything fits. */
export function continuesOn(report: BlockReport | undefined): number | null {
  if (!report) return null;
  if (report.printedWholeOn !== null) return report.printedWholeOn;
  return report.overflow > 0 ? report.continuesOn : null;
}

/**
 * One block on the page: its frame and title from the layout (until the engine's page is drawn under it), a ↪ chip when it
 * continues on another page, and when selected the three resize handles. Its name says the badges (§15).
 */
export function BlockView(p: BlockViewProps) {
  const { block: b, cat } = p;
  const r = p.rect;
  const name = kindName(cat, b.kind);
  const title = titleOf(cat, b);
  const frame = frameOf(cat, b);
  const arr = arrangementOf(cat, b);
  const known = !!kindOf(cat, b.kind);
  const badges = badgesOf(p.report, p.baseSize);
  const cont = continuesOn(p.report);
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
      {p.selected && <>
        <span className="le-h le-h-e" data-h="e" aria-hidden="true" />
        <span className="le-h le-h-s" data-h="s" aria-hidden="true" />
        <span className="le-h le-h-se" data-h="se" aria-hidden="true" />
      </>}
      {cont !== null && <span className="le-chip-cont" data-continues={cont} aria-hidden="true"><ContinuesIcon />{cont}</span>}
    </div>
  );
}
