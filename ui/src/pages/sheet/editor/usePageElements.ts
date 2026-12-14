/**
 * The stacked pages' elements (§11 redesign): a ref that always points at the current page (keyboard focus, adding),
 * the page under a pointer (a new block dragged from Add block), and scrolling a page into view (the rail, page actions).
 */
import { type RefObject, useCallback, useMemo, useRef } from "react";

export interface PageElements {
  /** The current layout page's element. */
  pageRef: RefObject<HTMLDivElement>;
  /** The callback ref of layout page `index`. */
  set(index: number, el: HTMLDivElement | null): void;
  /** The designed page under a point. */
  at(clientX: number, clientY: number): { index: number; el: HTMLElement } | null;
  /** Scroll a stacked page (by its key) to the top of the pane. */
  scrollTo(key: string): void;
}

export function usePageElements(page: number, scrollRef: RefObject<HTMLElement>): PageElements {
  const els = useRef(new Map<number, HTMLDivElement>());
  const now = useRef(page);
  now.current = page;
  // A getter, so every reader sees the page that is current when it reads.
  const pageRef = useMemo(() => ({ get current() { return els.current.get(now.current) ?? null; } }) as RefObject<HTMLDivElement>, []);
  const set = useCallback((index: number, el: HTMLDivElement | null) => {
    if (el) els.current.set(index, el);
    else els.current.delete(index);
  }, []);
  const at = useCallback((x: number, y: number) => {
    for (const [index, el] of els.current) {
      const r = el.getBoundingClientRect();
      if (x >= r.left && x <= r.right && y >= r.top && y <= r.bottom) return { index, el };
    }
    return null;
  }, []);
  const scrollTo = useCallback((key: string) => {
    requestAnimationFrame(() => {
      const sheet = [...(scrollRef.current?.querySelectorAll<HTMLElement>(".le-sheet") ?? [])].find((el) => el.dataset.key === key);
      sheet?.scrollIntoView?.({ block: "start" });
    });
  }, [scrollRef]);
  return { pageRef, set, at, scrollTo };
}
