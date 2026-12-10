/**
 * The editor's own toasts (bottom end, an Undo button for 7 s after a swap or a removal, §11.2.5 / §11.3) and its
 * assertive live region (§15).
 */
import { useCallback, useEffect, useRef, useState } from "react";

/** How long a toast with Undo stays (§11.3: 7 seconds). */
export const UNDO_TOAST_MS = 7000;
/** Plain toasts. */
export const TOAST_MS = 4500;

export interface EditorToast {
  id: number;
  text: string;
  tone: "info" | "error";
  undo?: () => void;
}

export function useEditorToasts(): { toasts: EditorToast[]; push(text: string, opts?: { undo?: () => void; tone?: "info" | "error" }): void; dismiss(id: number): void } {
  const [toasts, setToasts] = useState<EditorToast[]>([]);
  const seq = useRef(0);
  const timers = useRef(new Set<ReturnType<typeof setTimeout>>());
  useEffect(() => {
    const live = timers.current;
    return () => live.forEach(clearTimeout);
  }, []);
  const dismiss = useCallback((id: number) => setToasts((cur) => cur.filter((t) => t.id !== id)), []);
  const push = useCallback((text: string, opts: { undo?: () => void; tone?: "info" | "error" } = {}) => {
    const id = ++seq.current;
    setToasts((cur) => [...cur.slice(-2), { id, text, tone: opts.tone ?? "info", ...(opts.undo ? { undo: opts.undo } : {}) }]);
    const t = setTimeout(() => { timers.current.delete(t); dismiss(id); }, opts.undo ? UNDO_TOAST_MS : opts.tone === "error" ? UNDO_TOAST_MS : TOAST_MS);
    timers.current.add(t);
  }, [dismiss]);
  return { toasts, push, dismiss };
}

/** The live region's text; repeating the same text still announces (it is cleared first). */
export function useLive(): [string, (text: string) => void] {
  const [text, setText] = useState("");
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  useEffect(() => () => { if (timer.current) clearTimeout(timer.current); }, []);
  const say = useCallback((t: string) => {
    setText("");
    if (timer.current) clearTimeout(timer.current);
    timer.current = setTimeout(() => setText(t), 30);
  }, []);
  return [text, say];
}
