/**
 * The editor's file actions (§11.1): open another layout, Save / Save as, Set as default, Export, Import (button or a file
 * dropped on the editor), the Classic switch and Close, each asking about unsaved changes first.
 */
import { type ChangeEvent, type DragEvent, Fragment, createElement, useCallback, useEffect, useRef, useState } from "react";
import type { LayoutImportResult } from "../../../api/contract";
import { useConfirm } from "../../../components";
import { downloadBase64 } from "../../../lib/files";
import { useApi } from "../../../state/ApiContext";
import { errorMessage } from "../../../state/useAsync";
import type { SheetLookState } from "../pickers";
import { useLayoutImport } from "../pickers/useLayoutImport";
import { claimLayoutFiles } from "./layoutDrops";
import { NameDialog, defaultSaveAsName } from "./NameDialog";
import type { LayoutDoc } from "./useLayoutDoc";

export interface FileDeps {
  doc: LayoutDoc;
  look: SheetLookState;
  say(text: string): void;
  toast(text: string, opts?: { tone?: "info" | "error" }): void;
  onClose(): void;
}

export function useEditorFile({ doc, look, say, toast, onClose }: FileDeps) {
  const api = useApi();
  const confirm = useConfirm();
  const fileRef = useRef<HTMLInputElement>(null);
  const [naming, setNaming] = useState<{ initial: string; resolve(n: string | null): void } | null>(null);
  const summary = look.list?.layouts.find((l) => l.id === doc.sourceId) ?? null;
  const builtin = summary?.builtin ?? doc.sourceId?.startsWith("builtin:") ?? false;

  const report = useCallback((e: unknown) => { const m = errorMessage(e); say(m); toast(m, { tone: "error" }); }, [say, toast]);

  const askName = useCallback((initial: string) => new Promise<string | null>((resolve) => setNaming({ initial, resolve })), []);

  /** Save; a built-in or `as` asks for a name and saves a copy. Returns the stored id, or null when cancelled or failed. */
  const save = useCallback(async (as = false): Promise<string | null> => {
    const layout = doc.layout;
    if (!layout) return null;
    try {
      if (as || builtin) {
        const name = await askName(defaultSaveAsName(layout.name, builtin));
        if (!name) return null;
        const r = await api.saveLayout({ layout: { ...layout, name }, saveAs: true });
        doc.markSaved(r.layout.id, r.layout);
        await look.refresh();
        say(`Saved as "${r.layout.name}" in My layouts.`);
        toast(`Saved as "${r.layout.name}" in My layouts.`);
        return r.layout.id;
      }
      const r = await api.saveLayout({ layout });
      doc.markSaved(r.layout.id, r.layout);
      await look.refresh();
      say(`Saved "${r.layout.name}".`);
      toast(`Saved "${r.layout.name}".`);
      return r.layout.id;
    } catch (e) { report(e); return null; }
  }, [api, askName, builtin, doc, look, report, say, toast]);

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

  const pick = useCallback(async (id: string) => {
    if (id === doc.sourceId || !(await settle())) return;
    if (await doc.load(id)) say(`Opened ${look.list?.layouts.find((l) => l.id === id)?.name ?? "the layout"}.`);
  }, [doc, look.list, say, settle]);

  const setDefault = useCallback(async () => {
    let id = doc.sourceId;
    if (doc.dirty) {
      const r = await confirm({ title: "Save first?", body: "The default layout is the saved one. Save your changes and make it the default?", confirmLabel: "Save and set" });
      if (r !== "confirm") return;
      id = await save();
    }
    if (!id) return;
    await look.setDefault(id);
    const name = look.list?.layouts.find((l) => l.id === id)?.name ?? doc.layout?.name ?? "";
    say(`Every character's sheet now uses "${name}".`);
    toast(`Every character's sheet now uses "${name}".`);
  }, [confirm, doc.dirty, doc.layout?.name, doc.sourceId, look, save, say, toast]);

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
    void look.refresh();
    say(`Imported ${r.layout.name}.${r.unplaced.length ? ` ${r.unplaced.length} blocks wait in the unplaced tray.` : ""}`);
  }, [doc, look, say]);
  const { start, dialogs: importDialogs } = useLayoutImport(imported);

  const importFile = useCallback(async (file: File | undefined) => {
    if (!file || !(await settle())) return;
    await start(file);
  }, [settle, start]);
  // Layout files dropped on the desktop app (native drop) or opened with Borealis open here while the editor shows.
  useEffect(() => claimLayoutFiles((f) => void importFile(f)), [importFile]);
  const onImportFile = useCallback((e: ChangeEvent<HTMLInputElement>) => {
    const f = e.target.files?.[0];
    e.target.value = "";
    void importFile(f);
  }, [importFile]);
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

  const close = useCallback(async () => { if (await settle()) onClose(); }, [onClose, settle]);

  const dialogs = createElement(Fragment, null,
    importDialogs,
    naming && createElement(NameDialog, { initial: naming.initial, onDone: (n: string | null) => { naming.resolve(n); setNaming(null); } }),
  );

  return { fileRef, builtin, save, pick, setDefault, exportFile, onImportFile, onDragOver, onDrop, classic, close, dialogs };
}
