/**
 * The ⋯ menu beside the layout picker (§11 redesign): Save as, Layout settings, the page actions, Import, Export, Paper,
 * Zoom, the ink-saving look, Keyboard shortcuts and Discard changes. The page items also open on a rail thumbnail.
 */
import type { SheetPaper } from "../../../api/contract";
import type { MenuEntry } from "./PopupMenu";
import { ZOOM_STEPS, type Zoom, zoomLabel } from "./zoom";

export interface LayoutMenuState {
  /** The page the page items act on (a layout page index). */
  page: number;
  pageCount: number;
  paper: SheetPaper;
  zoom: Zoom;
  ink: boolean;
  classic: boolean;
  dirty: boolean;
  mac: boolean;
}

export interface PageActions {
  addPage(): void;
  duplicatePage(): void;
  movePage(delta: number): void;
  removePage(): void;
  pageSettings(): void;
}

export interface LayoutMenuActions extends PageActions {
  saveAs(): void;
  layoutSettings(): void;
  importFile(): void;
  exportFile(): void;
  paper(p: SheetPaper): void;
  zoom(z: Zoom): void;
  ink(on: boolean): void;
  shortcuts(): void;
  discard(): void;
}

const PAPER_NAMES: Record<SheetPaper, string> = { letter: "Letter", a4: "A4" };

/** The page items, for the ⋯ menu and a rail thumbnail's context menu. */
export function pageEntries(s: Pick<LayoutMenuState, "page" | "pageCount">, a: PageActions): MenuEntry[] {
  return [
    { id: "page-add", label: "Add a page", onSelect: a.addPage },
    { id: "page-dup", label: "Duplicate this page", onSelect: a.duplicatePage },
    { id: "page-up", label: "Move this page earlier", disabled: s.page === 0, onSelect: () => a.movePage(-1) },
    { id: "page-down", label: "Move this page later", disabled: s.page >= s.pageCount - 1, onSelect: () => a.movePage(1) },
    { id: "page-remove", label: "Remove this page", disabled: s.pageCount < 2, onSelect: a.removePage },
    { id: "page-settings", label: "Page settings...", onSelect: a.pageSettings },
  ];
}

export function layoutMenuEntries(s: LayoutMenuState, a: LayoutMenuActions): MenuEntry[] {
  const mod = s.mac ? "⌘" : "Ctrl+";
  const shift = s.mac ? "⇧" : "Shift+";
  const zooms: Zoom[] = ["fit", ...ZOOM_STEPS];
  return [
    { id: "save-as", label: "Save as...", shortcut: `${shift}${mod}S`, onSelect: a.saveAs },
    { id: "layout-settings", label: "Layout settings...", onSelect: a.layoutSettings },
    { id: "sep-1", separator: true },
    ...pageEntries(s, a),
    { id: "sep-2", separator: true },
    { id: "import", label: "Import...", onSelect: a.importFile },
    { id: "export", label: "Export...", onSelect: a.exportFile },
    { id: "sep-3", separator: true },
    {
      id: "paper", label: `Paper: ${PAPER_NAMES[s.paper]}`,
      submenu: (["letter", "a4"] as SheetPaper[]).map((p) => ({ id: `paper-${p}`, label: PAPER_NAMES[p], role: "menuitemradio" as const, checked: s.paper === p, onSelect: () => a.paper(p) })),
    },
    {
      id: "zoom", label: `Zoom: ${zoomLabel(s.zoom)}`, shortcut: `${mod}+ ${mod}−`,
      submenu: zooms.map((z) => ({ id: `zoom-${z}`, label: zoomLabel(z), role: "menuitemradio" as const, checked: s.zoom === z, onSelect: () => a.zoom(z) })),
    },
    { id: "ink", label: "Ink-saving look", role: "menuitemcheckbox", checked: s.ink || s.classic, disabled: s.classic, onSelect: () => a.ink(!s.ink) },
    { id: "sep-4", separator: true },
    { id: "keys", label: "Keyboard shortcuts", shortcut: "?", onSelect: a.shortcuts },
    { id: "discard", label: "Discard changes", disabled: !s.dirty, onSelect: a.discard },
  ];
}
