import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { SheetPreview } from "../../api/contract";
import { Link, useSearchParams } from "react-router";
import { Alert, ShellSubTabs } from "../../components";
import "./sheet.css";
import { RequireCharacter } from "../../components/RequireCharacter";
import { downloadBase64 } from "../../lib/files";
import { whenSeen } from "../../lib/whenSeen";
import { useApi } from "../../state/ApiContext";
import { useCharacter } from "../../state/CharacterContext";
import { useSettings } from "../../state/SettingsContext";
import { errorMessage } from "../../state/useAsync";
import { GuideLink, useShell, useToast } from "../../components";
import { DetailField } from "../manage/DetailField";
import { mdiFileFind } from "@mdi/js";
import { MgIcon } from "../manage/mgIcons";
import { framePreviewHtml } from "./previewFrame";
import { regionPaper, deviceLanguages } from "../../lib/paper";
import { usePhone } from "../../lib/phone";
import { useNarrow } from "../../components/shell/useNarrow";
import { PhonePreview, PREVIEW_TITLE } from "./PhonePreview";
import { displayPath } from "../../lib/displayPath";
import { attunementWarnings } from "../equipment/attunement";
import { useSheetLook } from "./pickers";
import { LeavesOutLine, SheetLookPanel } from "./SheetLookPanel";
import { LAYOUT_SCREEN_TITLE, LayoutDesignScreen } from "./LayoutDesignScreen";
import { scrollBehavior } from "../../lib/motion";
import { latestRunner } from "./pickers/latestRunner";
import { DARK_INK_NOTE } from "../settings/SheetTab";
import { sheetDrawKey } from "./drawKey";

/** Least time between two preview redraws while the art slider is dragged (§9.9). */
const ART_PREVIEW_GAP_MS = 60;

/** #87: the layout editor (desktop only), loaded when first opened. */
const LayoutEditor = lazy(() => import("./editor/LayoutEditor").then((m) => ({ default: m.LayoutEditor })));

function Body() {
  const api = useApi();
  const toast = useToast();
  const { openSettings } = useShell();
  const { snapshot } = useCharacter();
  const { settings, loaded } = useSettings();
  const [preview, setPreview] = useState<SheetPreview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [phoneOpen, setPhoneOpen] = useState(false);
  // #87: layout, design and art amount; the editor (desktop) and the phone's Layout & design screen.
  const look = useSheetLook(snapshot?.id ?? null);
  const [editing, setEditing] = useState(false);
  /** The editor is ready to be seen; until then this page stays over it (editor/openState.ts). */
  const [shown, setShown] = useState(false);
  const cover = useRef<HTMLDivElement>(null);
  const [lookOpen, setLookOpen] = useState(false);
  /** Phones and tablets pick layouts and designs; layouts are edited on a computer only (S9, §12). */
  const mobile = settings.mobile;
  const phone = usePhone();
  const narrow = useNarrow();
  const pane = useRef<HTMLDivElement>(null);
  const id = snapshot?.id;
  const revision = snapshot?.dirty ? snapshot.name + snapshot.level.total : snapshot?.name;
  /** The device region's paper, used while the Paper setting is unset (TV1, B-147). */
  const options = useMemo(() => ({ defaultPaper: regionPaper(deviceLanguages()) }), []);

  /** Only the newest preview asked for is shown (a slow one must not cover a newer one). */
  const asked = useRef(0);
  /** Render the preview; `art` draws it at an amount not kept yet (the art slider being dragged), without the busy state. */
  const generate = useCallback(async (art?: number): Promise<boolean> => {
    if (!id) return false;
    const token = ++asked.current;
    const quiet = art !== undefined;
    if (!quiet) setLoading(true);
    try {
      const next = await api.renderSheet({ characterId: id, options: quiet ? { ...options, artAmount: art } : options });
      if (token !== asked.current) return true;
      setPreview(next);
      setError(null);
      return true;
    } catch (e) {
      if (token === asked.current) setError(`Unable to generate a preview of your character sheet. (${errorMessage(e)})`);
      return false;
    } finally { if (!quiet) setLoading(false); }
  }, [api, id, options]);

  /** B-239: changes when a saved Character sheet setting changes what the sheet draws (theme, paper, layout, art...). */
  const drawKey = useMemo(() => sheetDrawKey(settings.sheet), [settings.sheet]);

  // Phones show the preview only full-screen (TV2 C11/C16), so nothing is generated until Generate Preview is tapped. It
  // waits for the stored settings, so the defaults shown until then do not draw a preview that is at once drawn again.
  useEffect(() => {
    if (loaded && settings.sheet.autoGenerate && !phone && !editing) void generate();
  }, [loaded, settings.sheet.autoGenerate, generate, revision, phone, look.version, editing, drawKey]);

  // §9.9: a preview on screen follows the art slider while it is dragged (only art moves, so nothing reflows); the amount
  // is kept on release, which redraws once more through look.version.
  const hasPreview = preview !== null;
  const artRunner = useMemo(() => latestRunner((art: number) => generate(art), ART_PREVIEW_GAP_MS), [generate]);
  useEffect(() => () => artRunner.cancel(), [artRunner]);
  useEffect(() => {
    if (look.artPreview === null || !hasPreview || phone || editing) return;
    artRunner.push(look.artPreview);
  }, [look.artPreview, hasPreview, phone, editing, artRunner]);

  /** B-144: the result of a tap is always in sight: full-screen on phones, the pane scrolled into view on a narrow tablet. */
  const generateNow = async () => {
    if (phone) setPhoneOpen(true);
    const ok = await generate();
    if (ok && narrow && !phone) pane.current?.scrollIntoView({ block: "start", behavior: scrollBehavior() });
  };

  // B-143: the status bar's View sheet (`?preview=1`) opens the sheet with its preview generated, as Generate Preview does.
  const [params, setParams] = useSearchParams();
  const wantsPreview = params.get("preview") === "1";
  const runPreview = useRef(generateNow);
  runPreview.current = generateNow;
  useEffect(() => {
    if (!wantsPreview || !id) return;
    setParams((p) => { const next = new URLSearchParams(p); next.delete("preview"); return next; }, { replace: true });
    void runPreview.current();
  }, [wantsPreview, id, setParams]);

  const exportSheet = async () => {
    if (!id) return;
    try {
      const r = await api.exportSheet({ characterId: id, options: { format: "pdf", ...options } });
      if (r.dataBase64) downloadBase64(r.fileName, r.mime, r.dataBase64);
      // B-148: a phone save names where the file went, once the app is back on screen (Android opens the PDF viewer over
      // it); a cancelled picker says nothing. Desktop keeps its toast (U7).
      if (r.path && phone) { const saved = `Saved to ${displayPath(r.path)}`; whenSeen(() => toast.push(saved)); }
      else if (r.path) toast.push(`Saved to ${displayPath(r.path)}`);
      else if (r.dataBase64 || !phone) toast.push(`Exported ${r.fileName}`);
    } catch (e) { toast.push(errorMessage(e), "error"); }
  };
  const s = settings.sheet;
  const subTabs = <ShellSubTabs><div className="tabs sub"><span className="tab" aria-current="page">Character Sheet</span></div></ShellSubTabs>;
  // #87 (§11 redesign): the editor is this page with the sheet made editable, inside the same chrome (desktop only, §12).
  // Edit layout is one clean change (editor/openState.ts): the editor opens under this page, which stays on screen as it is
  // (its preview never reloads) until the editor is ready to be seen, then goes in the same frame.
  const editor = editing && !!id && !mobile;
  const covering = editor && !shown;
  useEffect(() => { cover.current?.toggleAttribute("inert", covering); }, [covering]);
  const closeEditor = useCallback((message?: string) => {
    setEditing(false);
    setShown(false);
    void look.refresh();
    if (message) toast.push(message);
  }, [look, toast]);
  const onShown = useCallback(() => setShown(true), []);
  return (
    <>
    {subTabs}
    {editor && shown ? null : (
    <div className={`v4-sheet${covering ? " v4-sheet-cover" : ""}`} ref={cover} aria-hidden={covering || undefined}>
      <div className="v4-sheet-left">
        <div className="v4-sheet-head"><h2>Generate preview</h2><GuideLink guide="print-character-sheet" /></div>
        <p className="lead">Build a preview of your sheet here, or write it straight to a PDF file. The app settings let you decide whether the form fields can be typed into, and whether spell, item, attack and feature cards are added after the sheet pages.</p>
        <div className="v4-sheet-link"><Link to="/settings?tab=sheet" onClick={(e) => { e.preventDefault(); openSettings("sheet"); }}><MgIcon name="cog" />Character sheet settings</Link></div>
        {!mobile && <SheetLookPanel look={look} />}
        {mobile && (
          <button type="button" className="v4-sheet-row" onClick={() => setLookOpen(true)}>
            <span>{LAYOUT_SCREEN_TITLE}</span>
            <small>{[look.list?.layouts.find((l) => l.id === look.list?.effectiveId)?.name, look.info?.design.label].filter(Boolean).join(" · ")}</small>
          </button>
        )}
        <div className="v4-sheet-btns">
          <button type="button" className="sh-btn" style={{ padding: "0 3px 0 6px", gap: 7 }} onClick={() => void generateNow()} disabled={loading}><svg className="icon" viewBox="6 2 12 20" style={{ width: 13, height: 17 }} aria-hidden focusable="false"><path d={mdiFileFind} /></svg>
            {/* Both labels share one grid cell, so the button keeps its width and Save does not move (B-144). */}
            <span className="sh-lbl"><span aria-hidden={loading ? "true" : undefined}>Generate Preview</span><span aria-hidden={loading ? undefined : "true"}>Generating...</span></span></button>
          <button type="button" className="sh-btn" style={{ marginLeft: -1, paddingLeft: 6, paddingRight: 5 }} onClick={() => void exportSheet()}><MgIcon name="pdf" />Save Character Sheet</button>
          {!mobile && <button type="button" className="sh-btn" onClick={() => setEditing(true)}>Edit layout</button>}
        </div>
        {s.theme === "dark" && <p className="lead v4-sheet-ink">{DARK_INK_NOTE}</p>}
        {snapshot && attunementWarnings(snapshot).map((w) => <Alert key={w} tone="warning">{w}</Alert>)}
        <div className="v4-sheet-sec">
          <h2>Additional fields</h2>
          <p className="lead">A few sheet fields cannot be filled in for you yet. Whatever you type below appears on the sheet unchanged.</p>
          <DetailField k="sheetAcNote" label="Armor class (conditional field)" area ok />
        </div>
      </div>
      {!phone && (
        <div className="v4-sheet-pane" ref={pane}>
          {preview ? <iframe title={PREVIEW_TITLE} sandbox="" srcDoc={framePreviewHtml(preview.html)} />
            : <p className={`v4-sheet-empty ${error ? "err" : ""}`} role={error ? "alert" : undefined}>{error ?? `No preview yet. Press Generate Preview to see your sheet (auto-generate is ${s.autoGenerate ? "on" : "off"}).`}</p>}
          {preview && error && <Alert tone="danger">{error}</Alert>}
          <LeavesOutLine look={look} />
        </div>
      )}
    </div>
    )}
    {editor && id ? (
      <Suspense fallback={null}>
        <LayoutEditor characterId={id} look={look} held={preview?.html ?? null} onShown={onShown} onClose={closeEditor} />
      </Suspense>
    ) : null}
    {mobile && lookOpen && (
      <LayoutDesignScreen look={look} characterId={id ?? null} characterName={snapshot?.name ?? ""} onClose={() => setLookOpen(false)} />
    )}
    {phone && phoneOpen && id && (
      <PhonePreview characterId={id} preview={preview} loading={loading} error={error} options={options} onSave={() => void exportSheet()} onClose={() => setPhoneOpen(false)} />
    )}
    </>
  );
}

export function SheetPage() {
  return <RequireCharacter><Body /></RequireCharacter>;
}
