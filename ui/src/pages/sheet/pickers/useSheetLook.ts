import { useCallback, useEffect, useRef, useState } from "react";
import type { DesignInfo, DesignSummary, LayoutList } from "../../../api/types/sheetLayout";
import { sheetPaper } from "../../../lib/paper";
import { useApi } from "../../../state/ApiContext";
import { useCharacter } from "../../../state/CharacterContext";
import { useSettings } from "../../../state/SettingsContext";
import { errorMessage } from "../../../state/useAsync";
import { clampArt } from "./inkUse";

export interface SheetLookState {
  /** The hidden switch (`features.sheetLayouts`); everything else is empty while it is off. */
  enabled: boolean;
  list: LayoutList | null;
  designs: DesignSummary[];
  info: DesignInfo | null;
  /** The art amount shown (live while the slider moves). */
  art: number;
  /** The amount the slider shows but has not kept yet (a drag in progress), else null: the Sheet preview follows it. */
  artPreview: number | null;
  error: string | null;
  /** Bumped after every change that alters the printed sheet (layout, Classic, design, art kept). */
  version: number;
  setDefault(id: string): Promise<void>;
  setClassic(on: boolean): Promise<void>;
  setDesign(design: string): Promise<void>;
  /** Show an amount without keeping it (the ink-use line follows). */
  previewArt(v: number): void;
  /** Keep an amount for this character. */
  commitArt(v: number): Promise<void>;
  refresh(): Promise<void>;
}

/** The Sheet page's layout, design and art amount for the open character (§9.2, §9.9, §10). */
export function useSheetLook(characterId: string | null): SheetLookState {
  const api = useApi();
  const { snapshot, mutate } = useCharacter();
  const { settings, replace } = useSettings();
  const enabled = settings.features?.sheetLayouts === true;
  const paper = sheetPaper(settings.sheet.paper);
  const [list, setList] = useState<LayoutList | null>(null);
  const [designs, setDesigns] = useState<DesignSummary[]>([]);
  const [info, setInfo] = useState<DesignInfo | null>(null);
  const [art, setArt] = useState<number>(settings.sheet.artDefault ?? 45);
  const [moving, setMoving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [version, setVersion] = useState(0);
  const ask = useRef(0);
  const design = snapshot?.details.sheetDesign;
  const stored = snapshot?.details.sheetArt;

  const loadInfo = useCallback(async (amount?: number) => {
    if (!enabled || !characterId) return;
    const token = ++ask.current;
    try {
      const next = await api.designInfo({ characterId, paper, ...(amount === undefined ? {} : { amount }) });
      if (token !== ask.current) return;
      setInfo(next);
      if (amount === undefined) { setArt(next.artAmount); setMoving(false); }
    } catch (e) { setError(errorMessage(e)); }
  }, [api, characterId, enabled, paper]);

  const refresh = useCallback(async () => {
    if (!enabled) return;
    try {
      const [l, d] = await Promise.all([api.listLayouts(), api.listDesigns()]);
      setList(l);
      setDesigns(d);
      setError(null);
    } catch (e) { setError(errorMessage(e)); }
    await loadInfo();
  }, [api, enabled, loadInfo]);

  // Reload when the character's design or amount changes (also after a Send to device reload).
  useEffect(() => { void refresh(); }, [refresh, design, stored, settings.sheet.artDefault, settings.sheet.theme]);

  const afterLayout = useCallback(async (next: LayoutList) => {
    setList(next);
    setError(null);
    replace(await api.getSettings());
    setVersion((v) => v + 1);
  }, [api, replace]);

  const guard = useCallback(async (fn: () => Promise<void>) => {
    try { await fn(); } catch (e) { setError(errorMessage(e)); }
  }, []);

  const setDefault = useCallback((id: string) => guard(async () => afterLayout(await api.setDefaultLayout({ layoutId: id }))), [afterLayout, api, guard]);
  const setClassic = useCallback((on: boolean) => guard(async () => afterLayout(await api.setClassic({ on }))), [afterLayout, api, guard]);
  const setDesign = useCallback((d: string) => guard(async () => {
    if (!characterId) return;
    await mutate((a, id) => a.setCharacterDesign({ characterId: id, design: d }));
    setVersion((v) => v + 1);
  }), [characterId, guard, mutate]);
  const previewArt = useCallback((v: number) => { const a = clampArt(v); setArt(a); setMoving(true); void loadInfo(a); }, [loadInfo]);
  const commitArt = useCallback((v: number) => guard(async () => {
    const a = clampArt(v);
    setMoving(false);
    if (!characterId || a === (stored ?? settings.sheet.artDefault)) return;
    await mutate((x, id) => x.setCharacterArt({ characterId: id, amount: a }));
    setVersion((n) => n + 1);
  }), [characterId, guard, mutate, settings.sheet.artDefault, stored]);

  return { enabled, list, designs, info, art, artPreview: moving ? art : null, error, version, setDefault, setClassic, setDesign, previewArt, commitArt, refresh };
}
