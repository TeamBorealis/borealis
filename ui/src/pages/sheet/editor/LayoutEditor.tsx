import { type KeyboardEvent, useCallback, useEffect, useMemo, useReducer, useRef, useState } from "react";
import type { SheetPaper } from "../../../api/contract";
import { sheetPaper } from "../../../lib/paper";
import { useCharacter } from "../../../state/CharacterContext";
import { useSettings } from "../../../state/SettingsContext";
import type { SheetLookState } from "../pickers";
import { designText } from "./announce";
import { BlockBar } from "./BlockBar";
import { EditorColumn, LayoutMenuButton } from "./EditorColumn";
import { LayoutSettingsDialog, PageSettingsDialog, ShortcutsDialog } from "./EditorDialogs";
import { EditorPane } from "./EditorPane";
import { EditorToasts } from "./EditorToasts";
import { cellRectPt, firstFree, paperGeometry } from "./geometry";
import { historyCommand, isTextTarget } from "./keyboard";
import { layoutMenuEntries, pageEntries, type LayoutMenuActions } from "./layoutMenu";
import { comfortableSize, findBlock, notOnSheet } from "./layoutOps";
import { afterPaint, openStart, openStep } from "./openState";
import { stackPages, type StackPage } from "./pageStack";
import { reportsOf } from "./previewPages";
import { drawnRects, type PtRect } from "./printedRects";
import { statusLine } from "./statusLine";
import { focusBlock, useBlockActions } from "./useBlockActions";
import { blockElement, type Ghost, useBlockDrag } from "./useBlockDrag";
import { useEditorFile } from "./useEditorFile";
import { useEditorToasts, useLive } from "./useEditorFeedback";
import { useLayoutDoc } from "./useLayoutDoc";
import { useLeaveGuard } from "./useLeaveGuard";
import { useNewBlockDrag } from "./useNewBlockDrag";
import { usePageActions } from "./usePageActions";
import { usePageElements } from "./usePageElements";
import { usePaneSize } from "./usePaneSize";
import { paneFit, pinchZoom, stepZoom, type Zoom, zoomKey } from "./zoom";
import "./editor.css";

/** Longest Edit layout stays in one opening phase, in case a picture never reports drawn (ms; `openState.ts`). */
const HOLD_MAX_MS = 3000;
/** Longest the Sheet preview stays over the editor while its layout or first page is not composed yet (ms). */
const STAGE_MAX_MS = 10_000;
const MAC = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform);

/** True when any part of `el` shows in the scroller. */
function inSight(el: HTMLElement | null, scroller: HTMLElement | null): boolean {
  if (!el || !scroller) return false;
  const a = el.getBoundingClientRect();
  const b = scroller.getBoundingClientRect();
  return a.bottom > b.top && a.top < b.bottom;
}

export interface LayoutEditorProps {
  characterId: string;
  /** The Sheet preview's last render, held over the editor's first page until that page is drawn (null: none). */
  held?: string | null;
  /** The editor is ready to be seen (`openState.ts`): until then the Sheet page keeps its preview over it. */
  onShown?(): void;
  /** The Sheet page's layout, design and art amount (the editor shows the same controls). */
  look: SheetLookState;
  /** Back to the preview; `message` is shown there. */
  onClose(message?: string): void;
}

/**
 * The desktop layout editor (§11 redesign, §11.2, §11.3, §15): the Sheet preview page with the sheet made editable. The
 * left column keeps the layout, Classic, design and art controls and swaps the buttons for Add block, undo, redo and Done;
 * the pane stacks the pages, and the selected block carries a small bar. The layout is one app-wide default; the design and
 * art amount belong to the character being previewed.
 */
export function LayoutEditor({ characterId, look, held = null, onShown, onClose }: LayoutEditorProps) {
  const { settings } = useSettings();
  const { snapshot } = useCharacter();
  const [paper, setPaper] = useState<SheetPaper>(() => sheetPaper(settings.sheet.paper));
  const [ink, setInk] = useState(settings.sheet.theme === "ink");
  const [zoom, setZoom] = useState<Zoom>("fit");
  const [deleteHint, setDeleteHint] = useState<string | null>(null);
  const [adding, setAdding] = useState(false);
  const [highlight, setHighlight] = useState<string | null>(null);
  const [dialog, setDialog] = useState<"layout" | "page" | "keys" | null>(null);
  const design = snapshot?.details.sheetDesign ?? "auto";
  const classic = look.list?.classic ?? false;
  /** S17: the Dark sheet setting shows the dark page here too, unless the ink-saving look is on (Classic included). */
  const dark = settings.sheet.theme === "dark" && !ink;
  const doc = useLayoutDoc(characterId, { design, artAmount: look.art, paper, ink: ink || (classic && !dark) });
  const { toasts, push, dismiss } = useEditorToasts();
  const [live, say] = useLive();
  const columnRef = useRef<HTMLElement>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const barRef = useRef<HTMLButtonElement>(null);
  const addRef = useRef<HTMLButtonElement>(null);
  const geometry = useMemo(() => paperGeometry(paper), [paper]);
  const cat = doc.catalogue;
  const layout = doc.layout;
  const preview = doc.preview;
  const page = Math.min(doc.history?.present.page ?? 0, Math.max(0, (layout?.pages.length ?? 1) - 1));
  const selected = doc.history?.present.selected ?? null;
  const stack = useMemo(() => stackPages(preview, layout), [preview, layout]);
  const reports = useMemo(() => reportsOf(preview, layout, page), [preview, layout, page]);
  const composedFor = doc.composedFor;
  const rectsOf = useCallback((i: number): Map<string, PtRect> =>
    drawnRects(layout?.pages[i], geometry, paper, reportsOf(preview, layout, i), composedFor), [composedFor, geometry, layout, paper, preview]);
  const rects = useMemo(() => rectsOf(page), [rectsOf, page]);
  const size = usePaneSize(scrollRef, !!layout);
  const rail = stack.length > 1;
  const fit = paneFit(size.width, size.height, geometry, rail);
  const scale = zoom === "fit" ? fit : zoom;
  const els = usePageElements(page, scrollRef);

  // §11 redesign: Edit layout is one clean change (openState.ts). The editor opens under the Sheet preview; it shows once
  // the held picture (the preview's first page, in the first page's own box at Fit) has painted, and the held picture goes
  // once the editor's own first page has painted under it. "Painted" is the picture's load plus two frames.
  const [open, step] = useReducer(openStep, held !== null, openStart);
  const settled = !!layout && size.measured && (!!preview || !!doc.error);
  const firstHtml = stack[0]?.html ?? "";
  useEffect(() => { if (settled) return afterPaint(() => step({ type: "settled" })); }, [settled]);
  useEffect(() => { if (doc.error || (preview && !firstHtml)) step({ type: "nothing" }); }, [doc.error, preview, firstHtml]);
  // Safety nets only: a picture that never reports drawn. The clock starts once the page's place is final (composing a
  // large sheet may take a while, and the Sheet preview stays on screen meanwhile); a layout that never comes gets longer.
  useEffect(() => {
    if (open.phase === "ready") return;
    const t = window.setTimeout(() => step({ type: "timeout" }), open.settled ? HOLD_MAX_MS : STAGE_MAX_MS);
    return () => window.clearTimeout(t);
  }, [open.phase, open.settled]);
  const shown = open.phase !== "staged";
  useEffect(() => { if (shown) onShown?.(); }, [shown, onShown]);
  // Pictures drawn after the editor is ready (every edit redraws the page) change nothing here.
  const opening = useRef(true);
  opening.current = open.phase !== "ready";
  const paints = useRef<(() => void)[]>([]);
  useEffect(() => () => paints.current.forEach((cancel) => cancel()), []);
  const painted = useCallback((type: "heldPainted" | "pagePainted") => {
    if (opening.current) paints.current.push(afterPaint(() => step({ type })));
  }, []);
  const onHeldLoad = useCallback(() => painted("heldPainted"), [painted]);
  const heldArt = useMemo(() => (held && open.phase !== "ready" ? { html: held, onLoad: onHeldLoad } : null), [held, open.phase, onHeldLoad]);

  // Open the layout in use once the list is here.
  const opened = useRef(false);
  useEffect(() => {
    if (opened.current || !look.list) return;
    opened.current = true;
    void doc.load(look.list.effectiveId);
  }, [doc, look.list]);

  // Announce the design after the user picks one (§15).
  const designAsked = useRef(false);
  useEffect(() => {
    if (designAsked.current && look.info) { designAsked.current = false; say(designText(look.info)); }
  }, [look.info, say]);

  const acts = useBlockActions({ doc, cat, page, placedOf: (id) => reports.get(id)?.placed, say, toast: push, barRef, pageRef: els.pageRef });
  const showPage = useCallback(() => requestAnimationFrame(() => els.pageRef.current?.closest<HTMLElement>(".le-sheet")?.scrollIntoView?.({ block: "start" })), [els.pageRef]);
  const pages = usePageActions({ doc, cat, page, say, onPage: showPage });
  const file = useEditorFile({ doc, look, say, toast: push, onClose });
  useLeaveGuard(doc.dirty, file.settle);
  const baseOf = useCallback((b: { fit?: { base?: number } }) => b.fit?.base ?? layout?.text.base ?? 7.5, [layout?.text.base]);
  const sizeOf = useCallback((kind: string) => comfortableSize(cat, { id: "", kind, x: 0, y: 0, w: 2, h: 2 }) ?? { w: 2, h: 2 }, [cat]);
  const refuse = useCallback((m: string) => { say(m); push(m); }, [push, say]);

  const drag = useBlockDrag({
    blocks: acts.blocks, geometry, rects, dropRef: columnRef,
    cb: {
      name: acts.name, baseOf, refuse,
      select: (id) => { if (id !== selected) doc.view({ page: (layout && findBlock(layout, id)?.page) ?? page, selected: id }); },
      swapPreview: (a, b) => doc.swap(page, a, b),
      place: acts.place,
      swap: (a, b, o) => { void acts.swap(a, b, o); },
      remove: acts.remove,
      deleteHint: setDeleteHint,
    },
  });
  const newDrag = useNewBlockDrag({
    geometry, pageAt: els.at, sizeOf, name: acts.name, refuse,
    blocksOf: (i) => layout?.pages[i]?.blocks ?? [],
    add: (kind, at, target) => { setAdding(false); acts.add(kind, at, target); },
  });

  // The highlighted Add block item shows where Enter would put it (§11 redesign).
  const addGhost = useMemo((): Ghost | null => {
    if (!adding || !highlight || newDrag.chip) return null;
    const s = sizeOf(highlight);
    const spot = firstFree(acts.blocks, s.w, s.h);
    return spot ? { key: "add", rect: spot, tone: "ok", label: acts.name(highlight) } : null;
  }, [acts, adding, highlight, newDrag.chip, sizeOf]);
  const ghostsOf = (i: number): Ghost[] => [
    ...(i === page ? drag.ghosts : []),
    ...(newDrag.ghostPage === i ? newDrag.ghosts : []),
    ...(i === page && addGhost ? [addGhost] : []),
  ];

  const undo = () => say(doc.undo() ? "Undone." : "Nothing to undo.");
  const redo = () => say(doc.redo() ? "Redone." : "Nothing to redo.");
  const zoomBy = (dir: 1 | -1) => setZoom(stepZoom(scale, dir));

  const onRootKey = (e: KeyboardEvent<HTMLElement> | globalThis.KeyboardEvent) => {
    if (isTextTarget(e.target)) return;
    const z = zoomKey(e);
    const mod = e.ctrlKey || e.metaKey;
    if (z) { e.preventDefault(); if (z === "fit") setZoom("fit"); else zoomBy(z === "in" ? 1 : -1); return; }
    if (mod && e.shiftKey && !e.altKey && e.key.toLowerCase() === "s") { e.preventDefault(); e.stopPropagation(); void file.save(true); return; }
    if (e.key === "?" && !mod && !e.altKey) { e.preventDefault(); setDialog("keys"); return; }
    const cmd = historyCommand(e);
    if (!cmd) return;
    e.preventDefault();
    if (cmd.type === "undo") undo();
    else redo();
  };
  // §11.3 "Ctrl/Cmd+Z works at any time": also when nothing has the focus, as after a block dragged onto the left column
  // is removed together with the focus it had.
  const rootKey = useRef(onRootKey);
  rootKey.current = onRootKey;
  useEffect(() => {
    const onBodyKey = (e: globalThis.KeyboardEvent) => { if (e.target === document.body) rootKey.current(e); };
    window.addEventListener("keydown", onBodyKey);
    return () => window.removeEventListener("keydown", onBodyKey);
  }, []);

  /**
   * Scrolling picks the current page, unless the focus is on the page's blocks or bar, or the selected block is still in
   * sight (its page stays current then).
   */
  const onScrolledTo = (i: number) => {
    if (i === page || document.activeElement?.closest?.(".le-page, .le-bar")) return;
    if (selected && inSight(blockElement(els.pageRef.current, selected), scrollRef.current)) return;
    doc.view({ page: i, selected: null });
  };
  const onGo = (s: StackPage) => { doc.view({ page: s.index, selected: null }); els.scrollTo(s.key); };

  const menuActions: LayoutMenuActions = {
    saveAs: () => void file.save(true), layoutSettings: () => setDialog("layout"),
    addPage: pages.add, duplicatePage: pages.duplicate, movePage: pages.move, removePage: () => void pages.remove(), pageSettings: () => setDialog("page"),
    importFile: () => void file.pickImport(), exportFile: () => void file.exportFile(),
    paper: setPaper, zoom: setZoom, ink: setInk, shortcuts: () => setDialog("keys"), discard: file.discard,
  };
  const pageCount = layout?.pages.length ?? 1;
  const menuEntries = () => layoutMenuEntries({ page, pageCount, paper, zoom, ink, classic: classic && !dark, dirty: doc.dirty, mac: MAC }, menuActions);

  const sel = selected ? layout?.pages[page]?.blocks.find((b) => b.id === selected) ?? null : null;
  const missing = preview?.notOnSheet ?? (layout ? notOnSheet(layout, cat).map((k) => k.name) : []);
  const accent = classic ? "#000000" : look.info?.design.accent ?? "#7a6a3a";

  return (
    <div className="v4-sheet le-root" onKeyDown={onRootKey} onDragOver={file.onDragOver} onDrop={file.onDrop} data-dirty={doc.dirty || undefined}>
      <EditorColumn
        columnRef={columnRef} look={look} error={doc.error} canUndo={doc.canUndo} canRedo={doc.canRedo}
        status={statusLine(preview, missing)} deleteHint={deleteHint}
        onUndo={undo} onRedo={redo} onDone={() => void file.done()}
        adding={adding} addRef={addRef} onAdding={(open) => { if (open) doc.view({ selected: null }); setAdding(open); }}
        panel={{
          layoutId: doc.sourceId, dirty: doc.dirty, menu: <LayoutMenuButton entries={menuEntries} />,
          onLayout: (id) => void file.pick(id), onClassic: (on) => void file.classic(on),
          onDesign: (d) => { designAsked.current = true; void look.setDesign(d); },
        }}
        add={{
          cat, layout, unplaced: doc.unplaced, name: acts.name, onHighlight: setHighlight,
          onAdd: (k) => acts.add(k), onReveal: acts.reveal, onPlaceUnplaced: acts.placeUnplaced, onDragStart: newDrag.start,
        }}
      />
      {layout ? (
        <EditorPane
          scrollRef={scrollRef} layout={layout} preview={preview} rectsOf={rectsOf} stack={stack} rail={rail} page={page} selected={selected} cat={cat}
          geometry={geometry} scale={scale} classic={classic} ink={ink} dark={dark} accent={accent} drag={drag} ghostsOf={ghostsOf}
          pageEl={els.set} onBlockKey={acts.onBlockKey} onSelect={(i, id) => doc.view({ page: i, selected: id })}
          onScrolledTo={onScrolledTo} onGo={onGo} onPinch={(dy) => setZoom(pinchZoom(scale, dy))}
          pageEntries={(i) => pageEntries({ page: i, pageCount }, menuActions)}
          onArtLoad={() => painted("pagePainted")} held={heldArt}
          bar={sel && (
            <BlockBar key={sel.id} layout={layout} block={sel} cat={cat} report={reports.get(sel.id)} rect={rects.get(sel.id) ?? cellRectPt(geometry, sel)} scale={scale} barRef={barRef}
              onChange={(p, m) => acts.patch(sel.id, p, m)} onRemove={() => acts.remove(sel.id)} onBack={() => focusBlock(els.pageRef.current, sel.id)}
              measureBetter={() => doc.better(page, sel.id)} />
          )}
        />
      ) : (
        <div className="v4-sheet-pane le-pane"><p className="v4-sheet-empty" role="status">{doc.error ? "" : "Opening the layout..."}</p></div>
      )}
      {newDrag.chip && <div className="le-chip" style={{ left: newDrag.chip.x, top: newDrag.chip.y }} aria-hidden="true">{newDrag.chip.name}</div>}
      <EditorToasts toasts={toasts} onDismiss={dismiss} />
      <div className="sr-only" aria-live="assertive" aria-atomic="true" data-testid="le-live">{live}</div>
      {file.dialogs}
      {dialog === "layout" && layout && <LayoutSettingsDialog layout={layout} cat={cat} onLayout={pages.layoutPatch} onClose={() => setDialog(null)} />}
      {dialog === "page" && layout && (
        <PageSettingsDialog layout={layout} page={page} number={stack.find((s) => s.kind === "designed" && s.index === page)?.number ?? null} cat={cat}
          onPage={pages.update} onOrder={pages.order} onResetOrder={pages.resetOrder} onClose={() => setDialog(null)} />
      )}
      {dialog === "keys" && <ShortcutsDialog mac={MAC} onClose={() => setDialog(null)} />}
    </div>
  );
}
