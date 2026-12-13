/**
 * Reduced motion (§15): the stylesheet turns animations and transitions off for `prefers-reduced-motion: reduce`
 * (styles/tokens.css); scrolls started from script follow the same choice here.
 */
export function prefersReducedMotion(): boolean {
  return typeof window !== "undefined" && typeof window.matchMedia === "function" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

/** "smooth", or "auto" when the user asked for less motion. */
export function scrollBehavior(): ScrollBehavior {
  return prefersReducedMotion() ? "auto" : "smooth";
}
