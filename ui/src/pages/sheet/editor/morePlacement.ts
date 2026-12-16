/**
 * Where More opens (§11 redesign): beside the block's bar, kept inside what the user can see, the editor pane's box cut
 * to the window. It moves up as far as it must to end above the bottom edge (never above the top edge); a panel taller
 * than the room scrolls inside instead of running off the screen.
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
