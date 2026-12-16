/**
 * The editor's file actions (§11 redesign): pick a layout (it becomes the one for every character, as on the preview page),
 * Done (saves: a built-in becomes "<name> (edited)" with no name prompt), Save as, Discard changes, Export, Import (the ⋯
 * menu or a file dropped on the editor) and the Classic switch, each asking about unsaved changes first. The editor always
 * edits the layout in use, so a saved copy or an imported layout is put in use too.
 */
import { type DragEvent, Fragment, createElement, useCallback, useEffect, useState } from "react";
import type { LayoutImportResult } from "../../../api/contract";
import { useConfirm } from "../../../components";
import { downloadBase64 } from "../../../lib/files";
import { useApi } from "../../../state/ApiContext";
import { errorMessage } from "../../../state/useAsync";
import type { SheetLookState } from "../pickers";
import { useLayoutImport } from "../pickers/useLayoutImport";
import { claimLayoutFiles } from "./layoutDrops";
import { NameDialog, defaultSaveAsName, editedName } from "./NameDialog";
import type { LayoutDoc } from "./useLayoutDoc";

export interface FileDeps {
  doc: LayoutDoc;
  look: SheetLookState;
  say(text: string): void;
  toast(text: string, opts?: { tone?: "info" | "error" }): void;
  /** Back to the preview page; `message` is shown there (the editor's own toasts close with it). */
  onClose(message?: string): void;
}

export function useEditorFile({ doc, look, say, toast, onClose }: FileDeps) {
  const api = useApi();
  const confirm = useConfirm();
  const [naming, setNaming] = useState<{ initial: string; resolve(n: string | null): void } | null>(null);
  const summary = look.list?.layouts.find((l) => l.id === doc.sourceId) ?? null;
  const builtin = summary?.builtin ?? doc.sourceId?.startsWith("builtin:") ?? false;

  const report = useCallback((e: unknown) => { const m = errorMessage(e); say(m); toast(m, { tone: "error" }); }, [say, toast]);

  const askName = useCallback((initial: string) => new Promise<string | null>((resolve) => setNaming({ initial, resolve })), []);

  /** Store a copy under `name` and put it in use. */
  const saveCopy = useCallback(async (name: string): Promise<{ id: string; name: string }> => {
    const layout = doc.layout!;
    const r = await api.saveLayout({ layout: { ...layout, name }, saveAs: true });
    doc.markSaved(r.layout.id, r.layout);
    await look.setDefault(r.layout.id);
    return { id: r.layout.id, name: r.layout.name };
  }, [api, doc, look]);

  /**
   * Save. `as` asks for a name and saves a copy; a built-in is never overwritten: it saves "<name> (edited)" without a
   * prompt. Returns the stored id and name, or null when cancelled or failed.
   */
  const save = useCallback(async (as = false): Promise<{ id: string; name: string } | null> => {
    const layout = doc.layout;
    if (!layout) return null;
    try {
      if (as || builtin) {
        const taken = (look.list?.layouts ?? []).map((l) => l.name);
        const name = as ? await askName(defaultSaveAsName(layout.name, builtin)) : editedName(layout.name, taken);
        if (!name) return null;
        const r = await saveCopy(name);
        const m = `Saved as "${r.name}" in My layouts.`;
        say(m);
        toast(m);
        return r;
      }
      const r = await api.saveLayout({ layout });
      doc.markSaved(r.layout.id, r.layout);
      await look.refresh();
      const m = `Saved "${r.layout.name}".`;
      say(m);
      toast(m);
      return { id: r.layout.id, name: r.layout.name };
    } catch (e) { report(e); return null; }
  }, [api, askName, builtin, doc, look, report, saveCopy, say, toast]);

  /** Ask before losing unsaved changes. True when it is fine to go on. */
  const settle = useCallback(async (): Promise<boolean> => {
    if (!doc.dirty) return true;
    const r = await confirm({
      title: "Unsaved changes",
      body: `"${doc.layout?.name ?? "This layout"}" has changes that are not saved.`,
      confirmLabel: "Discard changes",
      danger: true,
      extra: { label: "Save", value: "save" },
    });
    if (r === "save") return (await save()) !== null;
    return r === "confirm";
  }, [confirm, doc.dirty, doc.layout?.name, save]);

  /** The layout picker (§11 redesign): like the preview page's, the pick becomes the layout for every character. */
  const pick = useCallback(async (id: string) => {
    if (id === doc.sourceId || !(await settle())) return;
    await look.setDefault(id);
    if (await doc.load(id)) say(`Every character's sheet now uses "${look.list?.layouts.find((l) => l.id === id)?.name ?? "the layout"}".`);
  }, [doc, look, say, settle]);

  /** Done: save what changed, then back to the preview page. */
  const done = useCallback(async () => {
    if (!doc.dirty) { onClose(); return; }
    const r = await save();
    if (r) onClose(`Saved "${r.name}". Every character's sheet uses it.`);
  }, [doc.dirty, onClose, save]);

  /** Back to the saved layout, as one undo step. */
  const discard = useCallback(() => {
    if (!doc.dirty) return;
    doc.discard();
    say("Changes discarded. Ctrl+Z to undo.");
  }, [doc, say]);

  /** Export what the editor shows (§10): its draft, unsaved changes included (the edition's Borealis for a built-in). */
  const exportFile = useCallback(async () => {
    if (!doc.sourceId) return;
    try {
      const draft = doc.layout ? { layout: doc.layout } : {};
      const r = await api.exportLayout({ layoutId: doc.sourceId, ...draft });
      if (r.dataBase64) downloadBase64(r.fileName, r.mime, r.dataBase64);
      if (!r.dataBase64 && !r.path) return; // the save dialog was cancelled
      // The file name only: a path would show the user's home folder (screenshots, recordings).
      const m = `Exported ${r.fileName}.`;
      say(m);
      toast(m);
    } catch (e) { report(e); }
  }, [api, doc.layout, doc.sourceId, report, say, toast]);

  const imported = useCallback((r: LayoutImportResult) => {
    doc.adopt(r.summary.id, r.layout, r.unplaced);
    void look.setDefault(r.summary.id);
    const n = r.unplaced.length;
    say(`Imported ${r.layout.name}.${n ? ` ${n} ${n === 1 ? "block waits" : "blocks wait"} in Add block, under From the imported file.` : ""}`);
  }, [doc, look, say]);
  const { start, startRead, dialogs: importDialogs } = useLayoutImport(imported);
  /** ⋯ > Import...: the backend's open panel, in the folder Export... uses (the last layout folder, else Documents). */
  const pickImport = useCallback(async () => {
    try {
      const [picked] = await api.pickPath({ purpose: "layout-file" });
      if (!picked) return; // the dialog was cancelled
      const [file] = await api.takePickedFiles({ purpose: "layout-file", tokens: [picked.token] });
      if (!file || !(await settle())) return;
      await startRead(file.contentBase64, file.fileName);
    } catch (e) { report(e); }
  }, [api, report, settle, startRead]);

  const importFile = useCallback(async (file: File | undefined) => {
    if (!file || !(await settle())) return;
    await start(file);
  }, [settle, start]);
  // Layout files dropped on the desktop app (native drop) or opened with Borealis open here while the editor shows.
  useEffect(() => claimLayoutFiles((f) => void importFile(f)), [importFile]);
  const onDragOver = useCallback((e: DragEvent<HTMLElement>) => {
    if ([...e.dataTransfer.types].includes("Files")) { e.preventDefault(); e.dataTransfer.dropEffect = "copy"; }
  }, []);
  const onDrop = useCallback((e: DragEvent<HTMLElement>) => {
    const f = e.dataTransfer.files?.[0];
    if (!f) return;
    e.preventDefault();
    e.stopPropagation(); // the window-wide import (GlobalImport) must not take it too
    void importFile(f);
  }, [importFile]);

  const classic = useCallback(async (on: boolean) => {
    if (!(await settle())) return;
    await look.setClassic(on);
    try {
      const list = await api.listLayouts();
      await doc.load(list.effectiveId);
      say(on ? "Classic sheet on: black and white." : "Classic sheet off.");
    } catch (e) { report(e); }
  }, [api, doc, look, report, say, settle]);


  const dialogs = createElement(Fragment, null,
    importDialogs,
    naming && createElement(NameDialog, { initial: naming.initial, onDone: (n: string | null) => { naming.resolve(n); setNaming(null); } }),
  );

  return { builtin, save, settle, pick, done, discard, exportFile, pickImport, onDragOver, onDrop, classic, dialogs };
}
