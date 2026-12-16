/**
 * The layout being edited: loading, the undo history, saved state, the compose preview (§13) and the swap seam (§11.2).
 * The preview is asked for whenever the layout changes, which happens only on a drop, a resize end or an inspector change,
 * never on pointer moves (§11.1: relayout on drop); art-slider steps redraw while the slider is dragged (§9.9).
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type {
  ComposedPreview, LayoutCatalogue, SheetLayout, SheetPaper, SwapDirection, SwapOutcome, UnplacedBlockInfo,
} from "../../../api/contract";
import { useApi } from "../../../state/ApiContext";
import { errorMessage } from "../../../state/useAsync";
import { canRedo, canUndo, record, redo, setView, startHistory, undo, type History } from "./history";
import { layoutKey } from "./layoutOps";
import { latestRunner } from "../pickers/latestRunner";
import type { ComposedFor } from "./printedRects";

/** Least time between two previews while the art slider is dragged (§9.9: the page follows the drag). */
const ART_STEP_GAP_MS = 60;

export interface DocLook {
  design: string;
  artAmount: number;
  paper: SheetPaper;
  ink: boolean;
}

export interface LayoutDoc {
  catalogue: LayoutCatalogue | null;
  /** The list id of the loaded layout (`builtin:borealis` stays the pair id). */
  sourceId: string | null;
  history: History | null;
  layout: SheetLayout | null;
  dirty: boolean;
  preview: ComposedPreview | null;
  /** The layout and paper `preview` was composed for (it may be older than `layout` while a new one is on its way). */
  composedFor: ComposedFor | null;
  unplaced: UnplacedBlockInfo[];
  error: string | null;
  load(id: string): Promise<boolean>;
  /** Open a layout already in hand (after Save as or Import). */
  adopt(sourceId: string, layout: SheetLayout, unplaced?: UnplacedBlockInfo[]): void;
  commit(layout: SheetLayout, view?: { page?: number; selected?: string | null }): void;
  view(v: { page?: number; selected?: string | null }): void;
  undo(): boolean;
  redo(): boolean;
  canUndo: boolean;
  canRedo: boolean;
  markSaved(sourceId: string, layout: SheetLayout): void;
  /** Go back to the saved layout as one undoable step (⋯ menu, Discard changes). */
  discard(): void;
  setUnplaced(u: UnplacedBlockInfo[]): void;
  /** Drop `a` on `b` (§11.2): the engine's swap for this character and look. */
  swap(page: number, a: string, b: string): Promise<SwapOutcome | null>;
  /** The arrangement a block fits better in (§11.2.8), measured by the engine as a swap would; null when none. */
  better(page: number, block: string): Promise<string | null>;
  /** The block Alt+arrow swaps with (§11.2.7), from the engine; null when none. */
  neighbour(page: number, block: string, direction: SwapDirection): Promise<string | null>;
}

export function useLayoutDoc(characterId: string, look: DocLook): LayoutDoc {
  const api = useApi();
  const [catalogue, setCatalogue] = useState<LayoutCatalogue | null>(null);
  const [sourceId, setSourceId] = useState<string | null>(null);
  const [history, setHistory] = useState<History | null>(null);
  const [saved, setSaved] = useState<SheetLayout | null>(null);
  const savedKey = useMemo(() => layoutKey(saved), [saved]);
  const [composed, setComposed] = useState<{ preview: ComposedPreview; for: ComposedFor } | null>(null);
  const [unplaced, setUnplaced] = useState<UnplacedBlockInfo[]>([]);
  const [error, setError] = useState<string | null>(null);
  const ask = useRef(0);
  const layout = history?.present.layout ?? null;

  useEffect(() => {
    let live = true;
    api.layoutCatalogue().then((c) => { if (live) setCatalogue(c); }, (e) => { if (live) setError(errorMessage(e)); });
    return () => { live = false; };
  }, [api]);

  const adopt = useCallback((id: string, l: SheetLayout, u: UnplacedBlockInfo[] = []) => {
    setSourceId(id);
    setHistory(startHistory({ layout: l, page: 0, selected: null }));
    setSaved(l);
    setUnplaced(u);
    setError(null);
  }, []);

  const load = useCallback(async (id: string): Promise<boolean> => {
    try {
      adopt(id, await api.readLayout({ layoutId: id, characterId }));
      return true;
    } catch (e) {
      setError(errorMessage(e));
      return false;
    }
  }, [adopt, api, characterId]);

  // Relayout: the layout or the look changed. Art steps follow a drag at the engine's pace: one preview at a time, the
  // newest step next (only art moves, the layout never reflows). Each preview takes its token when it starts, so the one
  // in flight still shows while newer steps wait, and a later change makes it stale.
  const { design, artAmount, paper, ink } = look;
  const artSteps = useMemo(() => latestRunner((go: () => Promise<void>) => go(), ART_STEP_GAP_MS), []);
  useEffect(() => () => artSteps.cancel(), [artSteps]);
  const lastArt = useRef(artAmount);
  useEffect(() => {
    if (!layout) return;
    const run = () => {
      const token = ++ask.current;
      return api.composePreview({ characterId, layout, look: { design, artAmount }, paper, ink })
        .then((p) => { if (token === ask.current) setComposed({ preview: p, for: { layout, paper } }); }, (e) => { if (token === ask.current) setError(errorMessage(e)); });
    };
    if (lastArt.current !== artAmount) {
      lastArt.current = artAmount;
      artSteps.push(run);
    } else {
      artSteps.cancel();
      void run();
    }
  }, [api, artSteps, characterId, layout, design, artAmount, paper, ink]);

  const commit = useCallback((l: SheetLayout, v: { page?: number; selected?: string | null } = {}) => {
    setHistory((h) => (h ? record(h, { ...h.present, ...v, layout: l }) : h));
  }, []);
  const view = useCallback((v: { page?: number; selected?: string | null }) => setHistory((h) => (h ? setView(h, v) : h)), []);
  const latest = useRef<History | null>(null);
  latest.current = history;
  const step = useCallback((can: (h: History) => boolean, go: (h: History) => History) => {
    const h = latest.current;
    if (!h || !can(h)) return false;
    const next = go(h);
    latest.current = next;
    setHistory(next);
    return true;
  }, []);
  const doUndo = useCallback(() => step(canUndo, undo), [step]);
  const doRedo = useCallback(() => step(canRedo, redo), [step]);
  const markSaved = useCallback((id: string, l: SheetLayout) => {
    setSourceId(id);
    setSaved(l);
    setHistory((h) => (h ? { ...h, present: { ...h.present, layout: l } } : h));
  }, []);
  const discard = useCallback(() => { if (saved) commit(saved, { selected: null }); }, [commit, saved]);
  const swap = useCallback(async (page: number, a: string, b: string) => {
    if (!layout) return null;
    try {
      return await api.adaptSwap({ characterId, layout, look: { design, artAmount }, paper, ink, page, a, b });
    } catch (e) {
      setError(errorMessage(e));
      return null;
    }
  }, [api, characterId, layout, design, artAmount, paper, ink]);
  // Asked for the selected block only, so a failure (a layout the engine has not caught up with) is no error to show.
  const better = useCallback(async (page: number, block: string) => {
    if (!layout) return null;
    try {
      return await api.betterArrangement({ characterId, layout, look: { design, artAmount }, paper, ink, page, block });
    } catch {
      return null;
    }
  }, [api, characterId, layout, design, artAmount, paper, ink]);
  const neighbour = useCallback(async (page: number, block: string, direction: SwapDirection) => {
    if (!layout) return null;
    try {
      return await api.nearestNeighbour({ layout, page, block, direction });
    } catch (e) {
      setError(errorMessage(e));
      return null;
    }
  }, [api, layout]);

  return {
    catalogue, sourceId, history, layout, preview: composed?.preview ?? null, composedFor: composed?.for ?? null, unplaced, error,
    dirty: !!layout && layoutKey(layout) !== savedKey,
    load, adopt, commit, view, undo: doUndo, redo: doRedo,
    canUndo: !!history && canUndo(history), canRedo: !!history && canRedo(history),
    markSaved, discard, setUnplaced, swap, better, neighbour,
  };
}
