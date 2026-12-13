import { type KeyboardEvent, useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { SheetPaper } from "../../../api/contract";
import { sheetPaper } from "../../../lib/paper";
import { useCharacter } from "../../../state/CharacterContext";
import { useSettings } from "../../../state/SettingsContext";
import { useSheetLook } from "../pickers";
import { designText } from "./announce";
import { BlockInspector } from "./BlockInspector";
import { Canvas } from "./Canvas";
import { EditorToasts } from "./EditorToasts";
import { EditorToolbar, type Zoom } from "./EditorToolbar";
import { paperGeometry } from "./geometry";
import { historyCommand, isTextTarget } from "./keyboard";
import { notOnSheet } from "./layoutOps";
import { PageInspector } from "./PageInspector";
import { PageStrip } from "./PageStrip";
import { continuedFrom, designedPage, reportsOf } from "./previewPages";
import { Palette } from "./Palette";
import { StatusBar } from "./StatusBar";
import { UnplacedTray } from "./UnplacedTray";
import { useBlockActions } from "./useBlockActions";
import { useBlockDrag } from "./useBlockDrag";
import { useEditorFile } from "./useEditorFile";
import { useEditorToasts, useLive } from "./useEditorFeedback";
import { useFitScale } from "./useFitScale";
import { useLayoutDoc } from "./useLayoutDoc";
import { useNewBlockDrag } from "./useNewBlockDrag";
import { usePageActions } from "./usePageActions";
import "./editor.css";

export interface LayoutEditorProps {
  characterId: string;
  onClose(): void;
}

/**
 * The desktop layout editor (§11, §15): palette, canvas with drag / swap / resize, inspector, page strip and status bar.
 * The layout is one app-wide default; the design and art amount belong to the character being previewed.
 */
export function LayoutEditor({ characterId, onClose }: LayoutEditorProps) {
  const { settings } = useSettings();
  const { snapshot } = useCharacter();
  const look = useSheetLook(characterId);
  const [paper, setPaper] = useState<SheetPaper>(() => sheetPaper(settings.sheet.paper));
  const [ink, setInk] = useState(settings.sheet.theme === "ink");
  const [zoom, setZoom] = useState<Zoom>("fit");
  const [cont, setCont] = useState<number | null>(null);
  const [deleteHint, setDeleteHint] = useState<string | null>(null);
  const design = snapshot?.details.sheetDesign ?? "auto";
  const classic = look.list?.classic ?? false;
  const doc = useLayoutDoc(characterId, { design, artAmount: look.art, paper, ink: ink || classic });
  const { toasts, push, dismiss } = useEditorToasts();
  const [live, say] = useLive();
  const pageRef = useRef<HTMLDivElement>(null);
  const paletteRef = useRef<HTMLElement>(null);
  const stageRef = useRef<HTMLDivElement>(null);
  const inspectorRef = useRef<HTMLHeadingElement>(null);
  const geometry = useMemo(() => paperGeometry(paper), [paper]);
  const fit = useFitScale(stageRef, geometry);
  const scale = zoom === "fit" ? fit : zoom;
  const cat = doc.catalogue;
  const layout = doc.layout;
  const page = Math.min(doc.history?.present.page ?? 0, Math.max(0, (layout?.pages.length ?? 1) - 1));
  const selected = doc.history?.present.selected ?? null;
  const preview = doc.preview;
  const reports = useMemo(() => reportsOf(preview, layout, page), [preview, layout, page]);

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

  const acts = useBlockActions({ doc, cat, page, placedOf: (id) => reports.get(id)?.placed, say, toast: push, inspectorRef, pageRef });
  const pages = usePageActions({ doc, cat, page, say, onPage: () => setCont(null) });
  const file = useEditorFile({ doc, look, say, toast: push, onClose });
  const baseOf = useCallback((b: { fit?: { base?: number } }) => b.fit?.base ?? layout?.text.base ?? 7.5, [layout?.text.base]);

  const drag = useBlockDrag({
    blocks: acts.blocks, geometry, pageRef, paletteRef,
    cb: {
      name: acts.name, baseOf,
      select: (id) => { if (id !== selected) doc.view({ selected: id }); },
      swapPreview: (a, b) => doc.swap(page, a, b),
      place: acts.place,
      refuse: (m) => { say(m); push(m); },
      swap: (a, b, o) => { void acts.swap(a, b, o); },
      remove: acts.remove,
      paletteHint: setDeleteHint,
    },
  });
  const newDrag = useNewBlockDrag({
    blocks: acts.blocks, geometry, pageRef, name: acts.name, add: acts.add,
    sizeOf: (kind) => { const a = cat?.kinds.find((k) => k.id === kind)?.arrangements[0]; return { w: a?.w ?? 2, h: a?.h ?? 2 }; },
    refuse: (m) => { say(m); push(m); },
  });

  const onRootKey = (e: KeyboardEvent<HTMLDivElement> | globalThis.KeyboardEvent) => {
    if (isTextTarget(e.target)) return;
    const cmd = historyCommand(e);
    if (!cmd) return;
    e.preventDefault();
    if (cmd.type === "undo") { if (doc.undo()) say("Undone."); else say("Nothing to undo."); }
    else if (doc.redo()) say("Redone."); else say("Nothing to redo.");
  };
  // §11.3 "Ctrl/Cmd+Z works at any time": also when nothing has the focus, as after a block dragged onto the palette is
  // removed together with the focus it had.
  const rootKey = useRef(onRootKey);
  rootKey.current = onRootKey;
  useEffect(() => {
    const onBodyKey = (e: globalThis.KeyboardEvent) => { if (e.target === document.body) rootKey.current(e); };
    window.addEventListener("keydown", onBodyKey);
    return () => window.removeEventListener("keydown", onBodyKey);
  }, []);

  const sel = selected ? layout?.pages[page]?.blocks.find((b) => b.id === selected) ?? null : null;
  const continuation = cont !== null ? preview?.pages.find((x) => x.number === cont && x.kind.type === "continuation") ?? null : null;
  const pageHtml = continuation ? continuation.html : designedPage(preview, layout, page)?.html ?? "";
  const missing = preview?.notOnSheet ?? (layout ? notOnSheet(layout, cat).map((k) => k.name) : []);
  const accent = classic ? "#000000" : look.info?.design.accent ?? "#7a6a3a";
  const isDefault = !!doc.sourceId && look.list?.defaultId === doc.sourceId && !doc.dirty;

  return (
    <div className="le-root" onKeyDown={onRootKey} onDragOver={file.onDragOver} onDrop={file.onDrop} data-dirty={doc.dirty || undefined}>
      <h1 className="sr-only">Layout editor</h1>
      <EditorToolbar
        list={look.list} layoutId={doc.sourceId} dirty={doc.dirty} canUndo={doc.canUndo} canRedo={doc.canRedo} isDefault={isDefault}
        designs={look.designs} design={design} info={look.info} art={look.art} inkUse={look.info?.inkUse ?? preview?.inkUse ?? null}
        classic={classic} paper={paper} ink={ink} zoom={zoom} fileRef={file.fileRef}
        onPick={(id) => void file.pick(id)} onUndo={() => { if (doc.undo()) say("Undone."); }} onRedo={() => { if (doc.redo()) say("Redone."); }}
        onSave={() => void file.save()} onSaveAs={() => void file.save(true)} onSetDefault={() => void file.setDefault()}
        onExport={() => void file.exportFile()} onImportFile={file.onImportFile} onPaper={setPaper}
        onDesign={(d) => { designAsked.current = true; void look.setDesign(d); }} onInk={setInk}
        onArt={look.previewArt} onArtCommit={(v) => void look.commitArt(v)} onZoom={setZoom}
        onClassic={(on) => void file.classic(on)} onClose={() => void file.close()}
      />
      {(doc.error || look.error) && <div className="le-error" role="alert">{doc.error ?? look.error}</div>}
      <div className="le-main">
        <aside className="le-side">
          <Palette cat={cat} layout={layout} paletteRef={paletteRef} deleteHint={deleteHint} disabled={!layout || continuation !== null}
            onAdd={(k) => acts.add(k)} onDragStart={newDrag.start} />
          {doc.unplaced.length > 0 && <UnplacedTray items={doc.unplaced} name={acts.name} onPlace={acts.placeUnplaced} />}
        </aside>
        <section className="le-center" aria-label="Page">
          {layout && (
            <PageStrip layout={layout} page={page} continuation={cont} preview={preview}
              onPage={(i) => { setCont(null); doc.view({ page: i, selected: null }); }} onContinuation={setCont}
              onAdd={pages.add} onDuplicate={pages.duplicate} onMove={pages.move} onRemove={() => void pages.remove()} />
          )}
          <div className="le-canvas" ref={stageRef}>
            {layout && (
              <Canvas
                page={layout.pages[page] ?? null} pageIndex={page} continuation={continuation} cat={cat} geometry={geometry} scale={scale}
                html={pageHtml} continuedFrom={continuation ? continuedFrom(preview, continuation) : null} reports={reports} baseSize={layout.text.base} selected={selected} classic={layout.style === "classic" || classic}
                ink={ink} accent={accent} pageRef={pageRef} drag={drag} extraGhosts={newDrag.ghosts}
                onBlockKey={acts.onBlockKey} onSelect={(id) => doc.view({ selected: id })} onRemove={acts.remove}
              />
            )}
            {!layout && !doc.error && <p className="le-muted le-loading">Opening the layout…</p>}
          </div>
        </section>
        <aside className="le-insp" aria-label="Inspector">
          {layout && sel && (
            <BlockInspector key={sel.id} layout={layout} block={sel} cat={cat} report={reports.get(sel.id)}
              headingRef={inspectorRef} onChange={(p, m) => acts.patch(sel.id, p, m)} onRemove={() => acts.remove(sel.id)} />
          )}
          {layout && !sel && (
            <PageInspector layout={layout} page={page} cat={cat} info={look.info} classic={classic} art={look.art}
              inkUse={look.info?.inkUse ?? preview?.inkUse ?? null} onArt={look.previewArt} onArtCommit={(v) => void look.commitArt(v)}
              onPage={pages.update} onOrder={pages.order} onResetOrder={pages.resetOrder} onDuplicate={pages.duplicate}
              onRemovePage={() => void pages.remove()} onMovePage={pages.move} onLayout={pages.layoutPatch} />
          )}
        </aside>
      </div>
      <StatusBar preview={preview} info={look.info} notOnSheet={missing} classic={classic} />
      {newDrag.chip && <div className="le-chip" style={{ left: newDrag.chip.x, top: newDrag.chip.y }} aria-hidden="true">{newDrag.chip.name}</div>}
      <EditorToasts toasts={toasts} onDismiss={dismiss} />
      <div className="sr-only" role="status" aria-live="assertive" aria-atomic="true" data-testid="le-live">{live}</div>
      {file.dialogs}
    </div>
  );
}
