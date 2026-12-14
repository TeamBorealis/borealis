/**
 * Leaving the editor by a tab or another link with unsaved changes still asks (§11 redesign: the editor sits inside the
 * app's chrome now). The app's router has no navigation blocker (a HashRouter), so a click on a link to another page is
 * held while the editor asks, then followed when the changes are saved or discarded.
 */
import { useEffect, useRef } from "react";
import { useNavigate } from "react-router";

/** The route a link goes to ("#/build" or "/build" -> "/build"), or null for anything that is not an in-app route. */
export function linkRoute(href: string | null): string | null {
  if (href?.startsWith("#/")) return href.slice(1);
  if (href?.startsWith("/") && !href.startsWith("//")) return href;
  return null;
}

/** True when a route leaves the Sheet page. */
export function leavesSheet(route: string): boolean {
  const path = route.split(/[?#]/)[0] ?? route;
  return path !== "/sheet" && !path.startsWith("/sheet/");
}

export function useLeaveGuard(dirty: boolean, settle: () => Promise<boolean>): void {
  const nav = useNavigate();
  const live = useRef({ dirty, settle, nav });
  live.current = { dirty, settle, nav };
  useEffect(() => {
    const click = (e: MouseEvent) => {
      if (!live.current.dirty || e.defaultPrevented || e.button !== 0) return;
      const a = (e.target as Element | null)?.closest?.("a[href]");
      const route = linkRoute(a?.getAttribute("href") ?? null);
      if (!route || !leavesSheet(route)) return;
      e.preventDefault();
      e.stopPropagation();
      void live.current.settle().then((ok) => { if (ok) live.current.nav(route); });
    };
    document.addEventListener("click", click, true);
    return () => document.removeEventListener("click", click, true);
  }, []);
}
