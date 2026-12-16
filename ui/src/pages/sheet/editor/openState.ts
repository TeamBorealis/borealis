/**
 * How Edit layout opens (§11 redesign): one clean change from the Sheet preview to the editor, never an empty or white
 * page in between.
 *
 * - **staged**: the editor is mounted under the Sheet preview, which stays on screen untouched (SheetPage keeps it over
 *   the editor). Its chunk loads, the layout and its first page are composed, the pane is measured, and the held picture
 *   (the preview's first page, at the editor's Fit size and place) loads, all out of sight.
 * - **held**: the editor shows, with the held picture over its first page. It shows only once the picture has painted at
 *   its final place, so its first frame is the whole page at Fit.
 * - **ready**: the editor's own first page has painted under the held picture, which then goes in one step.
 *
 * A phase never goes back. When the editor's page paints before the held picture, staged goes straight to ready.
 */
export type OpenPhase = "staged" | "held" | "ready";

export interface OpenState {
  phase: OpenPhase;
  /** There is a preview to hold (none when the Sheet page had no preview). */
  hasHeld: boolean;
  /** The held picture has loaded and painted at its place. */
  heldPainted: boolean;
  /** The editor's first page has loaded and painted. */
  pagePainted: boolean;
  /** The page's place is final: the layout and its pages are here and the pane is measured (Fit is known). */
  settled: boolean;
}

export type OpenEvent =
  | { type: "settled" }
  | { type: "heldPainted" }
  | { type: "pagePainted" }
  /** Nothing to paint (an error, or a composed preview without page pictures): the editor shows as it is. */
  | { type: "nothing" }
  /** A picture never reported painted: the next phase anyway (a safety net, not the normal path). */
  | { type: "timeout" };

/** What the Sheet area shows in a phase: the Sheet preview, the held picture over the editor, or the editor's page. */
export type OpenPicture = "preview" | "held" | "page";

const RANK: Record<OpenPhase, number> = { staged: 0, held: 1, ready: 2 };

export function openStart(hasHeld: boolean): OpenState {
  return { phase: "staged", hasHeld, heldPainted: false, pagePainted: false, settled: false };
}

/** The phase the facts allow (never earlier than `from`). */
function phaseOf(s: OpenState, from: OpenPhase): OpenPhase {
  const next: OpenPhase = s.pagePainted && s.settled ? "ready"
    : s.hasHeld && s.heldPainted && s.settled ? "held"
      : "staged";
  return RANK[next] > RANK[from] ? next : from;
}

export function openStep(s: OpenState, e: OpenEvent): OpenState {
  switch (e.type) {
    case "settled": return withPhase({ ...s, settled: true }, s.phase);
    case "heldPainted": return withPhase({ ...s, heldPainted: true }, s.phase);
    case "pagePainted": return withPhase({ ...s, pagePainted: true }, s.phase);
    case "nothing": return { ...s, phase: "ready" };
    case "timeout": {
      if (s.phase === "ready") return s;
      // Staged too long: show the held picture when it has painted, else the editor as it is; held too long: the page.
      const phase: OpenPhase = s.phase === "staged" && s.hasHeld && s.heldPainted ? "held" : "ready";
      return { ...s, phase };
    }
  }
}

function withPhase(s: OpenState, from: OpenPhase): OpenState {
  const phase = phaseOf(s, from);
  return phase === s.phase ? s : { ...s, phase };
}

/** What is on screen in state `s`. */
export function openPicture(s: OpenState): OpenPicture {
  return s.phase === "staged" ? "preview" : s.phase === "held" ? "held" : "page";
}

/** Calls `f` after the next frame has been painted (two animation frames); returns a cancel function. */
export function afterPaint(f: () => void): () => void {
  let second = 0;
  const first = requestAnimationFrame(() => { second = requestAnimationFrame(f); });
  return () => { cancelAnimationFrame(first); cancelAnimationFrame(second); };
}
