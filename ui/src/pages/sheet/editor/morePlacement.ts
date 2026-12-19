/**
 * Where More opens (§11 redesign): beside the block's bar, kept inside what the user can see, the editor pane's box cut
 * to the window. It moves up as far as it must to end above the bottom edge (never above the top edge); a panel taller
 * than the room scrolls inside instead of running off the screen. Across, the room ends at the page rail: the rail's
 * numbers and thumbnails drew over a panel that ran under it (sheet-layouts tutorial, run 5), so More opens under the bar
 * when it would reach the rail, and moves left as far as it must to end before it (never past the pane's left edge).
 * Opened under the bar it never moves up over the bar (B-240: it covered its own toggle there): it stays under the bar, or
 * goes over it when there is more room above.
 */

/** Least room between More and the visible area's edges (px). */
export const PANEL_MARGIN_PX = 8;

export interface Span {
  top: number;
  bottom: number;
}

export interface MorePlacement {
  /** How far to move the panel up (px, >= 0). */
  lift: number;
  /** The panel's height cap (px), or null when its content fits. */
  maxHeight: number | null;
}

/** A horizontal span (px). */
export interface Across {
  left: number;
  right: number;
}

/**
 * The room across: the pane's box without its scrollbar (`inner`: its left edge plus its client width), cut to the window
 * and ending where the page rail starts (`railLeft`, null when no rail shows).
 */
export function visibleAcross(pane: Across, innerRight: number, railLeft: number | null, viewportWidth: number): Across {
  const right = Math.min(pane.right, innerRight, viewportWidth, railLeft ?? Infinity);
  return { left: Math.max(0, pane.left), right };
}

/** How far to move a panel at `left`, `width` px wide, to the left so it ends inside `room` (px, >= 0). */
export function shiftAcross(left: number, width: number, room: Across, margin = PANEL_MARGIN_PX): number {
  const over = left + width - (room.right - margin);
  const leftRoom = Math.max(0, left - (room.left + margin));
  return over > 0 ? Math.min(over, leftRoom) : 0;
}

/** The visible part of the pane: its box cut to the window. */
export function visibleRoom(pane: Span, viewportHeight: number): Span {
  return { top: Math.max(0, pane.top), bottom: Math.min(viewportHeight, pane.bottom) };
}

/** Place a panel whose natural top is `top` and whose content is `height` px tall inside `room`. */
export function placeMore(top: number, height: number, room: Span, margin = PANEL_MARGIN_PX): MorePlacement {
  const avail = Math.max(0, room.bottom - room.top - 2 * margin);
  const shown = Math.min(height, avail);
  const over = top + shown - (room.bottom - margin);
  const upRoom = Math.max(0, top - (room.top + margin));
  return { lift: over > 0 ? Math.min(over, upRoom) : 0, maxHeight: height > avail ? avail : null };
}

/**
 * Place a panel that opens under its bar (natural top `top`, `height` px of content) without covering the bar (B-240): under
 * the bar when it fits there or there is no more room above, else above the bar, the same gap away. Either way it scrolls
 * inside when it is taller than its side's room.
 */
export function placeOffBar(top: number, height: number, bar: Span, room: Span, margin = PANEL_MARGIN_PX): MorePlacement {
  const gap = Math.max(0, top - bar.bottom);
  const under = Math.max(0, room.bottom - margin - top);
  const over = Math.max(0, bar.top - gap - (room.top + margin));
  if (height <= under || under >= over) return { lift: 0, maxHeight: height > under ? under : null };
  const shown = Math.min(height, over);
  return { lift: top - (bar.top - gap - shown), maxHeight: height > over ? over : null };
}
