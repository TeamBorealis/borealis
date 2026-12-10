/**
 * The editor's undo stack (§11.1: undo/redo for every change). Each entry is an immutable layout snapshot plus the view it
 * was made in, so undoing a change on page 2 shows page 2 again. One swap or one removal is one entry.
 */
import type { SheetLayout } from "../../../api/contract";

export interface Snapshot {
  layout: SheetLayout;
  page: number;
  selected: string | null;
}

export interface History {
  past: Snapshot[];
  present: Snapshot;
  future: Snapshot[];
}

/** Most steps kept; older ones drop off. */
export const HISTORY_LIMIT = 200;

export function startHistory(present: Snapshot): History {
  return { past: [], present, future: [] };
}

/** Record a change: the present goes on the past, the redo list is cleared. */
export function record(h: History, next: Snapshot): History {
  if (next.layout === h.present.layout) return { ...h, present: next };
  const past = [...h.past, h.present];
  return { past: past.length > HISTORY_LIMIT ? past.slice(past.length - HISTORY_LIMIT) : past, present: next, future: [] };
}

/** Change only the view (page, selection): not an undo step. */
export function setView(h: History, view: { page?: number; selected?: string | null }): History {
  return { ...h, present: { ...h.present, ...view } };
}

export function canUndo(h: History): boolean {
  return h.past.length > 0;
}

export function canRedo(h: History): boolean {
  return h.future.length > 0;
}

export function undo(h: History): History {
  const prev = h.past[h.past.length - 1];
  if (!prev) return h;
  return { past: h.past.slice(0, -1), present: prev, future: [h.present, ...h.future] };
}

export function redo(h: History): History {
  const [next, ...rest] = h.future;
  if (!next) return h;
  return { past: [...h.past, h.present], present: next, future: rest };
}
