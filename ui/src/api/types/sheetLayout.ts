/**
 * Sheet layouts, designs and the layout editor (#87, specs/sheet-layout-editor/spec.md §8-§15).
 */
import type { SheetPaper } from "./settings";

/* ---------- The layout file (§8), as stored in `<name>.sheet-layout.json` ---------- */

export type LayoutStyle = "borealis" | "classic";
export type LayoutEdition = "any" | "2014" | "2024";
export type PageRole = "core" | "features" | "spells" | "inventory" | "story" | "other";
export type PrintRule = "always" | "has-content";
export type FrameId = "open" | "card" | "line" | "classic";
export type WhenEmpty = "frame" | "blank";

/** Per-block text sizes (§8 `fit`). Absent keys follow the layout's `text`. */
export interface BlockTextFit {
  shrink?: boolean;
  min?: number;
  base?: number;
}

/** One block on a designed page, in whole grid cells (12 x 58). Unknown keys round-trip. */
export interface LayoutBlock {
  id: string;
  kind: string;
  x: number;
  y: number;
  w: number;
  h: number;
  /** Absent = the kind's default arrangement. */
  arrangement?: string;
  /** Kind-specific options (`sort`, `columns`, `groups`, `bigNumber`...). */
  options?: Record<string, unknown>;
  fit?: BlockTextFit;
  /** Absent = the kind's default frame. */
  frame?: FrameId;
  /** Absent = the kind's default title; null = hidden. */
  title?: string | null;
  whenEmpty?: WhenEmpty;
}

export interface LayoutPage {
  id: string;
  role: PageRole;
  print: PrintRule;
  blocks: LayoutBlock[];
  /** Explicit reading order (block ids); absent = top, then start. */
  order?: string[];
}

export interface SheetLayout {
  format: "borealis.sheet-layout";
  version: number;
  id: string;
  name: string;
  description?: string;
  author?: string;
  createdWith?: string;
  /** Absent = "borealis". */
  style?: LayoutStyle;
  edition: LayoutEdition;
  grid: { columns: number; rows: number };
  text: { base: number; min: number };
  pages: LayoutPage[];
  /** `header`: "full" repeats the full page header on continuation pages; absent or "slim" uses the slim one. */
  continuation: { columns: number; header?: "full" | "slim" };
}

/* ---------- Catalogue (§6) ---------- */

export type BlockGroupId = "core" | "combat" | "spells" | "gear" | "story";
export type BlockFitId = "flow" | "whole" | "fill";

export interface ArrangementInfo {
  id: string;
  name: string;
  /** Comfortable size in cells. */
  w: number;
  h: number;
  /** Belongs to the Classic family (§6.1). */
  classic: boolean;
}

export interface BlockKindInfo {
  id: string;
  name: string;
  group: BlockGroupId;
  fit: BlockFitId;
  /** Its blocks chain; a copy of any other kind shows everything again. */
  repeat: boolean;
  /** Removing its last block leaves content off the sheet (§11.3). */
  core: boolean;
  frame: FrameId;
  /** Default heading; null = no heading row. */
  title: string | null;
  /** The first is the default. */
  arrangements: ArrangementInfo[];
}

export interface LayoutCatalogue {
  kinds: BlockKindInfo[];
  /** 12 x 58, 2 x 2 floor, text floor 3, warning below 6, base 6-10, min 3-8. */
  grid: {
    columns: number;
    rows: number;
    floor: number;
    textFloor: number;
    textWarn: number;
    baseRange: [number, number];
    minRange: [number, number];
  };
}

/* ---------- Layout list and storage (§10) ---------- */

export interface LayoutThumbBlock {
  kind: string;
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface LayoutSummary {
  /** `builtin:borealis` (the edition pair), `builtin:compact`, `builtin:classic`, `builtin:blank`, or a user layout's UUID. */
  id: string;
  name: string;
  description: string;
  author: string;
  builtin: boolean;
  style: LayoutStyle;
  edition: LayoutEdition;
  /** One entry per designed page: the block rectangles, for the picker thumbnail. */
  thumbnail: { blocks: LayoutThumbBlock[] }[];
  /** User layouts: when the file was last edited (Unix ms); null for built-ins. */
  editedMs: number | null;
}

export interface LayoutList {
  /** Built-ins (picker order), then the user's layouts (by name). */
  layouts: LayoutSummary[];
  /** The `sheet.layout` setting as stored. */
  defaultId: string;
  /** The layout the sheet uses: `defaultId`, or `builtin:borealis` when that layout is missing on this device. */
  effectiveId: string;
  /** The Classic switch (§10.1): the effective default is a Classic-style layout. */
  classic: boolean;
  /** "Your default layout is not on this device, so the sheet uses Borealis." when it fell back; else null. */
  note: string | null;
  /** Names of core kinds the effective layout has no block for (§11.3: "This layout leaves out: ..."). */
  leavesOut: string[];
}

export interface LayoutProblemInfo {
  page: number | null;
  block: number | null;
  message: string;
  action: "adjusted" | "unplaced";
}

export interface UnplacedBlockInfo {
  page: number;
  block: LayoutBlock;
}

export interface LayoutSaved {
  /** The layout as stored (a built-in saves as a copy with a new id, "<name> (edited)", same `style`). */
  layout: SheetLayout;
  /** True when a copy was made (built-in, or Save as). */
  copied: boolean;
  list: LayoutList;
}

export type LayoutConflict = "replace" | "keepBoth";

export interface LayoutImportResult {
  /** "conflict": a layout with this id exists and nothing was written; call again with `onConflict`. */
  status: "imported" | "conflict";
  /** The layout as stored (or as it would be stored), offending blocks removed. */
  layout: SheetLayout;
  summary: LayoutSummary;
  problems: LayoutProblemInfo[];
  /** Blocks that broke the grid rules, for the editor's "unplaced" tray. */
  unplaced: UnplacedBlockInfo[];
  /** Name of the existing layout with the same id (status "conflict"). */
  existingName: string | null;
  list: LayoutList;
}

/* ---------- Designs (§9) ---------- */

export type DesignKind = "general" | "class" | "expansion";

export interface DesignSummary {
  /** `general`, `class.wizard`, `expansion.wizard.evoker`. */
  id: string;
  name: string;
  kind: DesignKind;
  /** Expansions: their class design's id. */
  classId: string | null;
  /** `#RRGGBB`. */
  accent: string;
}

export type InkTier = "low" | "medium" | "high";

export interface InkUse {
  tier: InkTier;
  /** About this share of the page is covered by art. */
  percent: number;
  /** The art adds about this much to the PDF (kB); shown only in the editor (U22). */
  pdfKb: number;
}

export interface DesignInfo {
  /** The stored choice: "auto", "borealis" or a design id. */
  choice: string;
  /** The resolved design. */
  design: { id: string; name: string; label: string; accent: string; kind: DesignKind };
  /** Why Auto chose it ("Wizard · Evoker expansion: Wizard 7 is the highest class ..."), or the fallback note. */
  reason: string;
  /** The chosen design is missing on this device; Auto was used. */
  fellBack: boolean;
  /** The amount in use (the character's, else the app default). */
  artAmount: number;
  /** The character has no amount of its own (follows `sheet.artDefault`). */
  artFollowsDefault: boolean;
  inkUse: InkUse;
}

/* ---------- Editor seams: compose preview and swap (§11, §13) ---------- */

export interface SheetLook {
  /** "auto", "borealis" or a design id. */
  design: string;
  artAmount: number;
}

export interface RectPt {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** What a printed page is (`{"type":"designed","index":0}`). */
export type PageKind =
  /** Designed page `index` of the pages that printed (pages a print rule skipped are not counted). */
  | { type: "designed"; index: number }
  /** A continuation page after designed page `index`. */
  | { type: "continuation"; index: number }
  /** A page of generated cards (after the layout's pages). */
  | { type: "cards" };

/** One page of the preview: a complete HTML document holding only this page. */
export interface PreviewPage {
  html: string;
  kind: PageKind;
  /** Printed page number (1-based). */
  number: number;
}

/** What became of one placed block (§11.2, build contract). */
export interface BlockReport {
  /** Printed page number (1-based) of the block's designed page. */
  page: number;
  /** Id of the designed page (`LayoutPage.id`). */
  pageId: string;
  blockId: string;
  /** The block's name as the editor shows it: its title, else its kind's name. */
  name: string;
  rect: RectPt;
  arrangement: string;
  /** Body text size used (pt). */
  fittedSize: number;
  /** Content entries (rows, features, sections) printed in the block. */
  placed: number;
  /** Entries that went on in a later block or on a continuation page. */
  overflow: number;
  /** Printed page number where the rest continues. */
  continuesOn: number | null;
  /** A whole block printed in full on this page number instead. */
  printedWholeOn: number | null;
  warnings: string[];
}

/** Which design a composed sheet drew and why (§9.2). */
export interface DesignReport {
  id: string;
  name: string;
  reason: string;
  /** The chosen design is missing on this device and Auto was used. */
  fellBack: boolean;
}

export interface ComposedPreview {
  /** Every page, cards included, each as its own document. */
  pages: PreviewPage[];
  blocks: BlockReport[];
  /** Names of core kinds with content for this character that no block shows (§11.3). */
  notOnSheet: string[];
  /** Every page the sheet prints (`pages.length`): `sheetPageCount + cardPageCount`. */
  pageCount: number;
  /** The sheet's own pages: designed pages that printed and their continuation pages. */
  sheetPageCount: number;
  /** Pages of generated cards after the sheet (the card settings). */
  cardPageCount: number;
  design: DesignReport;
  /** The art's print cost (no art in a Classic-style layout). */
  inkUse: InkUse;
}

/** What became of one of the two swapped blocks. */
export interface SwapBlock {
  blockId: string;
  /** "Weapons & damage cantrips". */
  name: string;
  /** Its new rectangle in cells: x, y, w, h. */
  cells: [number, number, number, number];
  /** The arrangement it takes there. */
  arrangement: string;
  arrangementName: string;
  arrangementChanged: boolean;
  /** Text size it prints at there (pt). */
  fittedSize: number;
  overflow: number;
  continuesOn: number | null;
  printedWholeOn: number | null;
  /** What changed, for the ghost and the toast: "→ 3 columns, text 7.2 pt", "fits". */
  detail: string;
  /** The ghost's label: "Skills: → 3 columns, text 7.2 pt". */
  badge: string;
}

export interface SwapOutcome {
  /** The layout with both blocks exchanged and adapted (one undo step restores the old one). */
  layout: SheetLayout;
  /** Block `a`, then block `b`. */
  blocks: [SwapBlock, SwapBlock];
  /** "Swapped Weapons & damage cantrips (→ name, hit, damage, fits) and Skills (→ 3 columns, text 7.2 pt)." */
  toast: string;
}

/** An Alt+arrow direction (§11.2.7). */
export type SwapDirection = "left" | "right" | "up" | "down";

export interface ComposePreviewRequest {
  characterId: string;
  layout: SheetLayout;
  look: SheetLook;
  paper: SheetPaper;
  ink: boolean;
}

/** Drop block `a` on block `b` of designed page `page` (an index into `layout.pages`). */
export interface AdaptSwapRequest extends ComposePreviewRequest {
  page: number;
  a: string;
  b: string;
}

/** Block `block` of designed page `page`: which arrangement fits it better (§11.2.8). */
export interface BetterArrangementRequest extends ComposePreviewRequest {
  page: number;
  block: string;
}
