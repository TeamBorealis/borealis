/**
 * Keyboard map of the layout editor (spec §15): arrows move a focused block one cell, Shift+arrows resize it (end / bottom
 * edge), Alt+arrows swap it with its neighbour, Enter opens its options, Delete / Backspace remove it, Escape cancels.
 * Ctrl/Cmd+Z undoes and Ctrl/Cmd+Shift+Z (or Ctrl+Y) redoes anywhere in the editor except in text fields.
 */
export type EditorCommand =
  | { type: "move"; dx: number; dy: number }
  | { type: "resize"; dx: number; dy: number }
  | { type: "swap"; dx: number; dy: number }
  | { type: "remove" }
  | { type: "options" }
  | { type: "cancel" }
  | { type: "undo" }
  | { type: "redo" };

export interface KeyInput {
  key: string;
  altKey?: boolean;
  shiftKey?: boolean;
  ctrlKey?: boolean;
  metaKey?: boolean;
}

const ARROWS: Record<string, [number, number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};

/** Undo / redo shortcuts, for the whole editor. */
export function historyCommand(e: KeyInput): EditorCommand | null {
  if (!(e.ctrlKey || e.metaKey) || e.altKey) return null;
  const k = e.key.toLowerCase();
  if (k === "z") return e.shiftKey ? { type: "redo" } : { type: "undo" };
  if (k === "y" && !e.shiftKey) return { type: "redo" };
  return null;
}

/** The command a key press on a focused block means, or null. */
export function blockCommand(e: KeyInput): EditorCommand | null {
  const history = historyCommand(e);
  if (history) return history;
  if (e.ctrlKey || e.metaKey) return null;
  const arrow = ARROWS[e.key];
  if (arrow) {
    const [dx, dy] = arrow;
    if (e.altKey) return { type: "swap", dx, dy };
    if (e.shiftKey) return { type: "resize", dx, dy };
    return { type: "move", dx, dy };
  }
  if (e.altKey || e.shiftKey) return null;
  if (e.key === "Delete" || e.key === "Backspace") return { type: "remove" };
  if (e.key === "Enter") return { type: "options" };
  if (e.key === "Escape") return { type: "cancel" };
  return null;
}

/** Text fields keep their own keys (typing, their own undo). */
export function isTextTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable) return true;
  if (target instanceof HTMLTextAreaElement) return true;
  return target instanceof HTMLInputElement && !["checkbox", "radio", "range", "button"].includes(target.type);
}
