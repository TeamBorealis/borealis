import type { ChangeEvent, RefObject } from "react";
import type { DesignInfo, DesignSummary, InkUse, LayoutList, SheetPaper } from "../../../api/contract";
import { ArtSlider, CLASSIC_ART_TEXT, ClassicSwitch, DesignPicker, LayoutPicker } from "../pickers";
import { LAYOUT_FILE_ACCEPT } from "../pickers";
import { ComboBox } from "../../../components/controls/Controls";

export type Zoom = "fit" | 0.75 | 1 | 1.25;
export const ZOOMS: { value: Zoom; label: string }[] = [
  { value: "fit", label: "Fit" }, { value: 0.75, label: "75%" }, { value: 1, label: "100%" }, { value: 1.25, label: "125%" },
];
const ZOOM_OPTIONS = ZOOMS.map((z) => ({ value: String(z.value), label: z.label }));

export interface EditorToolbarProps {
  list: LayoutList | null;
  layoutId: string | null;
  dirty: boolean;
  canUndo: boolean;
  canRedo: boolean;
  isDefault: boolean;
  designs: DesignSummary[];
  design: string;
  info: DesignInfo | null;
  art: number;
  inkUse: InkUse | null;
  classic: boolean;
  paper: SheetPaper;
  ink: boolean;
  zoom: Zoom;
  fileRef: RefObject<HTMLInputElement>;
  onPick(id: string): void;
  onUndo(): void;
  onRedo(): void;
  onSave(): void;
  onSaveAs(): void;
  onSetDefault(): void;
  onExport(): void;
  onImportFile(e: ChangeEvent<HTMLInputElement>): void;
  onPaper(p: SheetPaper): void;
  onDesign(d: string): void;
  onInk(on: boolean): void;
  onArt(v: number): void;
  onArtCommit(v: number): void;
  onZoom(z: Zoom): void;
  onClassic(on: boolean): void;
  onClose(): void;
}

const isMac = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform);
const MOD = isMac ? "⌘" : "Ctrl+";

/** The editor's toolbar (§11.1): layout, history, file actions, paper, look, zoom and the Classic switch. */
export function EditorToolbar(p: EditorToolbarProps) {
  return (
    <div className="le-bar" role="toolbar" aria-label="Layout editor">
      <div className="le-grp">
        {p.list && p.layoutId && <LayoutPicker list={p.list} value={p.layoutId} dirty={p.dirty} onChange={p.onPick} />}
      </div>
      <span className="le-sep" />
      <div className="le-grp">
        <button type="button" className="le-btn" onClick={p.onUndo} disabled={!p.canUndo} aria-keyshortcuts="Control+Z Meta+Z" title={`Undo (${MOD}Z)`}>Undo</button>
        <button type="button" className="le-btn" onClick={p.onRedo} disabled={!p.canRedo} aria-keyshortcuts="Control+Shift+Z Meta+Shift+Z" title={`Redo (${MOD}Shift+Z)`}>Redo</button>
      </div>
      <span className="le-sep" />
      <div className="le-grp">
        <button type="button" className="le-btn pri" onClick={p.onSave} disabled={!p.dirty}>Save</button>
        <button type="button" className="le-btn" onClick={p.onSaveAs}>Save as…</button>
        <button type="button" className="le-btn" onClick={p.onSetDefault} disabled={p.isDefault} title="Every character's sheet uses the default layout">
          {p.isDefault ? "Default layout" : "Set as default"}
        </button>
        <button type="button" className="le-btn" onClick={p.onExport}>Export</button>
        <button type="button" className="le-btn" onClick={() => p.fileRef.current?.click()}>Import…</button>
        <input ref={p.fileRef} type="file" accept={LAYOUT_FILE_ACCEPT} hidden aria-label="Import a layout file" onChange={p.onImportFile} />
      </div>
      <span className="le-sep" />
      <div className="le-grp" role="group" aria-label="Paper">
        <span className="le-lbl" aria-hidden="true">Paper</span>
        <span className="le-seg">
          <button type="button" aria-pressed={p.paper === "letter"} onClick={() => p.onPaper("letter")}>Letter</button>
          <button type="button" aria-pressed={p.paper === "a4"} onClick={() => p.onPaper("a4")}>A4</button>
        </span>
      </div>
      <span className="le-sep" />
      <div className="le-grp">
        <DesignPicker designs={p.designs} value={p.design} info={p.info} onChange={p.onDesign} />
        <label className="le-chk"><input type="checkbox" checked={p.ink} onChange={(e) => p.onInk(e.target.checked)} disabled={p.classic} /> Ink</label>
        {p.classic
          ? <span className="le-classic-art">{CLASSIC_ART_TEXT}</span>
          : <ArtSlider id="le-art-bar" value={p.art} inkUse={p.inkUse} showPdfKb onChange={p.onArt} onCommit={p.onArtCommit} />}
      </div>
      <span className="le-sep" />
      <div className="le-grp">
        <label className="le-lbl" htmlFor="le-zoom">Zoom</label>
        <ComboBox id="le-zoom" value={String(p.zoom)} options={ZOOM_OPTIONS} onChange={(v) => p.onZoom(v === "fit" ? "fit" : (Number(v) as Zoom))} />
        <ClassicSwitch on={p.classic} onChange={p.onClassic} />
      </div>
      <span className="le-grow" />
      <button type="button" className="le-btn" onClick={p.onClose}>Close</button>
    </div>
  );
}
