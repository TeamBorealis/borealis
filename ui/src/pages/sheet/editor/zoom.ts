/**
 * Zoom of the editor's pages (§11 redesign): it opens at Fit page (one whole page in the pane); Ctrl/Cmd with + and −
 * step through fixed sizes, Ctrl/Cmd+0 fits again, a pinch (wheel with Ctrl) zooms smoothly, and the ⋯ menu lists them.
 */
export type Zoom = "fit" | number;

export const ZOOM_STEPS = [0.5, 0.75, 1, 1.25, 1.5, 2] as const;
export const ZOOM_MIN = 0.3;
export const ZOOM_MAX = 2.5;
/**
 * Smallest Fit scale. Fit may go below ZOOM_MIN: a pane narrower than a page at ZOOM_MIN (a window about 1080 px wide
 * or less) still shows the whole page, with no horizontal scrollbar (B-241). This floor only guards a pane barely laid out.
 */
export const FIT_MIN = 0.1;

/** CSS px per pt. */
export const PX_PER_PT = 4 / 3;

/** Room around a page at Fit (px): above and below it, and on each side. */
export const FIT_PAD_Y = 24;
export const FIT_PAD_X = 20;
/**
 * Room kept free beside each page, on both sides (px), for the ↪ chips that sit just off the paper (`chips.ts`): the
 * `.le-sheet` padding in `editor.css`.
 */
export const CHIP_ROOM_PX = 48;

const clampZoom = (z: number): number => Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, Math.round(z * 100) / 100));

/** Room the page rail takes at the pane's right edge (px), only while it shows (more than one page). */
export const RAIL_SPACE_PX = 64;

/**
 * Fit page in the pane (§11 redesign): the page is centred in the pane as on the preview page; while the rail shows, the
 * page is centred in the room left of it.
 */
export function paneFit(widthPx: number, heightPx: number, page: { width: number; height: number }, rail: boolean): number {
  return fitScale(widthPx - (rail ? RAIL_SPACE_PX : 0), heightPx, page);
}

/** The scale that shows one whole page (rounded down, so nothing scrolls at Fit with one page). */
export function fitScale(widthPx: number, heightPx: number, page: { width: number; height: number }): number {
  if (widthPx <= 0 || heightPx <= 0) return 1;
  const s = Math.min((widthPx - 2 * (FIT_PAD_X + CHIP_ROOM_PX)) / (page.width * PX_PER_PT), (heightPx - FIT_PAD_Y) / (page.height * PX_PER_PT));
  return Math.max(FIT_MIN, Math.floor(s * 100) / 100);
}

/** The next step in (`dir` 1) or out (-1) from the scale shown now. */
export function stepZoom(shown: number, dir: 1 | -1): number {
  const eps = 1e-3;
  const next = dir > 0 ? ZOOM_STEPS.find((s) => s > shown + eps) : [...ZOOM_STEPS].reverse().find((s) => s < shown - eps);
  return next ?? (dir > 0 ? ZOOM_STEPS[ZOOM_STEPS.length - 1]! : ZOOM_STEPS[0]!);
}

/** A pinch: the wheel's delta scales smoothly. */
export function pinchZoom(shown: number, deltaY: number): number {
  return clampZoom(shown * Math.exp(-deltaY / 200));
}

/** "Fit page" or "125%". */
export function zoomLabel(z: Zoom): string {
  return z === "fit" ? "Fit page" : `${Math.round(z * 100)}%`;
}

/** The zoom command of a key press (Ctrl/Cmd with +, =, − or 0), or null. */
export function zoomKey(e: { key: string; ctrlKey?: boolean; metaKey?: boolean; altKey?: boolean }): "in" | "out" | "fit" | null {
  if (!(e.ctrlKey || e.metaKey) || e.altKey) return null;
  if (e.key === "+" || e.key === "=") return "in";
  if (e.key === "-" || e.key === "_") return "out";
  if (e.key === "0") return "fit";
  return null;
}
