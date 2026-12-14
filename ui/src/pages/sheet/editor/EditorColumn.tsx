/**
 * The editor's left column (§11 redesign): the preview page's column with its buttons swapped. The same layout picker (with
 * the ⋯ menu beside it), Classic, design and art amount; then Add block, undo, redo and Done; then one quiet status line.
 * The whole column is the drop target that removes a dragged block.
 */
import { type ChangeEvent, type PointerEvent, type ReactNode, type RefObject, useRef, useState } from "react";
import type { LayoutCatalogue, SheetLayout, UnplacedBlockInfo } from "../../../api/contract";
import { type LookPanelEditor, SheetLookPanel } from "../SheetLookPanel";
import { LAYOUT_FILE_ACCEPT, type SheetLookState } from "../pickers";
import { AddBlockList } from "./AddBlockList";
import { CheckIcon, DotsIcon, PlusIcon, RedoIcon, UndoIcon } from "./icons";
import { type MenuEntry, PopupMenu } from "./PopupMenu";

const isMac = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform);
const MOD = isMac ? "⌘" : "Ctrl+";

export interface EditorColumnProps {
  columnRef: RefObject<HTMLElement>;
  look: SheetLookState;
  panel: LookPanelEditor;
  error: string | null;
  canUndo: boolean;
  canRedo: boolean;
  status: string | null;
  /** "Drop here to remove <name>" while a block is dragged over the column. */
  deleteHint: string | null;
  fileRef: RefObject<HTMLInputElement>;
  onImportFile(e: ChangeEvent<HTMLInputElement>): void;
  onUndo(): void;
  onRedo(): void;
  onDone(): void;
  /** Add block. */
  adding: boolean;
  addRef: RefObject<HTMLButtonElement>;
  onAdding(open: boolean): void;
  add: {
    cat: LayoutCatalogue | null;
    layout: SheetLayout | null;
    unplaced: readonly UnplacedBlockInfo[];
    name(kind: string): string;
    onHighlight(kind: string | null): void;
    onAdd(kind: string): void;
    onReveal(kind: string): void;
    onPlaceUnplaced(index: number): void;
    onDragStart(e: PointerEvent<HTMLElement>, kind: string): void;
  };
  children?: ReactNode;
}

export function EditorColumn(p: EditorColumnProps) {
  return (
    <aside ref={p.columnRef} className={`v4-sheet-left le-col${p.deleteHint ? " drop-del" : ""}`} aria-label="Layout editor">
      {p.deleteHint && <div className="le-del" role="status">{`Drop here to remove ${p.deleteHint}`}</div>}
      <h2 className="le-h2">Edit layout</h2>
      <SheetLookPanel look={p.look} editor={p.panel} />
      {p.error && <p className="le-error" role="alert">{p.error}</p>}
      <div className="v4-sheet-btns le-btns">
        <button ref={p.addRef} type="button" className={`sh-btn le-add-btn${p.adding ? " open" : ""}`} data-add-block aria-expanded={p.adding} aria-controls={p.adding ? "le-add-list" : undefined}
          disabled={!p.add.layout} onClick={() => p.onAdding(!p.adding)}><PlusIcon />Add block</button>
        <button type="button" className="sh-btn le-ico" aria-label="Undo" title={`Undo (${MOD}Z)`} aria-keyshortcuts="Control+Z Meta+Z" disabled={!p.canUndo} onClick={p.onUndo}><UndoIcon /></button>
        <button type="button" className="sh-btn le-ico" aria-label="Redo" title={`Redo (${MOD}Shift+Z)`} aria-keyshortcuts="Control+Shift+Z Meta+Shift+Z" disabled={!p.canRedo} onClick={p.onRedo}><RedoIcon /></button>
        <span className="le-grow" />
        <button type="button" className="sh-btn le-done" onClick={p.onDone}><CheckIcon />Done</button>
        {p.adding && <AddBlockList {...p.add} onClose={(back) => { p.onAdding(false); if (back) p.addRef.current?.focus(); }} />}
      </div>
      <p className="le-status" role="status">{p.status ?? ""}</p>
      <input ref={p.fileRef} type="file" accept={LAYOUT_FILE_ACCEPT} hidden aria-label="Import a layout file" onChange={p.onImportFile} />
      {p.children}
    </aside>
  );
}

/** The ⋯ button beside the layout picker (no aria-haspopup, WB-26: aria-expanded and aria-controls tell the state) and its menu (layout, page and view actions). */
export function LayoutMenuButton({ entries }: { entries: () => MenuEntry[] }) {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  return (
    <>
      <button ref={button} type="button" className={`sl-pick-btn le-menu-btn${open ? " open" : ""}`} aria-label="Layout menu" aria-expanded={open} aria-controls={open ? "le-layout-menu" : undefined}
        onClick={() => setOpen((o) => !o)} onKeyDown={(e) => { if (e.key === "ArrowDown") { e.preventDefault(); setOpen(true); } }}><DotsIcon /></button>
      {open && <PopupMenu id="le-layout-menu" label="Layout menu" entries={entries()} className="le-layout-menu" onClose={() => { setOpen(false); button.current?.focus(); }} />}
    </>
  );
}
