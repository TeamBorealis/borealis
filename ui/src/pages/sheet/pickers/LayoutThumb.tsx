import type { LayoutThumbBlock } from "../../../api/types/sheetLayout";
import "./pickers.css";

/** Letter page and grid (§5) in points; thumbnails use Letter proportions on every paper. */
const PAGE = { w: 612, h: 792, left: 42, top: 40, col: 44.5, row: 12, gutter: 6 } as const;

export interface LayoutThumbProps {
  pages: { blocks: LayoutThumbBlock[] }[];
  /** Which designed page to draw (default the first). */
  page?: number;
  /** Width in px (default 46). */
  width?: number;
}

/** A small drawing of a layout page's block arrangement (§10: the picker thumbnail). Decorative. */
export function LayoutThumb({ pages, page = 0, width = 46 }: LayoutThumbProps) {
  const blocks = pages[page]?.blocks ?? [];
  return (
    <svg className="sl-thumb" viewBox={`0 0 ${PAGE.w} ${PAGE.h}`} width={width} height={Math.round((width * PAGE.h) / PAGE.w)} aria-hidden="true" focusable="false">
      <rect x="0" y="0" width={PAGE.w} height={PAGE.h} className="sl-thumb-page" />
      {blocks.map((b, i) => (
        <rect key={i} className="sl-thumb-block" x={PAGE.left + b.x * PAGE.col} y={PAGE.top + b.y * PAGE.row}
          width={Math.max(1, b.w * PAGE.col - PAGE.gutter)} height={Math.max(1, b.h * PAGE.row - PAGE.gutter)} />
      ))}
    </svg>
  );
}
